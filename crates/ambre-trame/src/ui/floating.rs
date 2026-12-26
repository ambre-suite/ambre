//! The charts and the pictures over the cells, as the view holds them.

use ambre_core::id::{Floating, Id};

use crate::message::{FloatingSheet, FloatingView};

/// The objects of the active sheet, from the back to the front.
#[derive(Clone, Debug, Default)]
pub struct FloatingViews {
    held: Vec<FloatingView>,
}

impl FloatingViews {
    /// Take an answer of the Logic thread. It names every object, and carries
    /// the ones that changed.
    pub fn take(&mut self, sheet: FloatingSheet) {
        let mut known = std::mem::take(&mut self.held);
        let mut changed = sheet.changed;
        let mut held = |id: &Id<Floating>| {
            let of = |views: &mut Vec<FloatingView>| {
                let at = views.iter().position(|view| view.id == *id)?;
                Some(views.swap_remove(at))
            };
            of(&mut changed).or_else(|| of(&mut known))
        };
        self.held = sheet.order.iter().filter_map(&mut held).collect();
    }

    /// The objects, from the back to the front.
    #[must_use]
    pub fn all(&self) -> &[FloatingView] {
        &self.held
    }
}
