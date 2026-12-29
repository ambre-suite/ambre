//! The topic and the category of a channel, as the sidebar and the header read
//! them (the Murmure channels spec).

use super::Sidebar;
use crate::message::{CatalogPosition, CategoryView, ChannelPlacing};
use ambre_bus::{ChannelName, ChannelPlace, Rank};
use ambre_core::id::{Category, Channel, Id, Space};

impl Sidebar {
    /// Take the topic and the category an open private channel holds.
    pub fn set_placing(&mut self, channel: Id<Channel>, placing: ChannelPlacing) {
        self.placings.insert(channel, placing);
    }

    /// Take the names and the categories the relay's listing carried, whole.
    pub fn set_hints(&mut self, hints: &[ChannelName]) {
        self.hints = hints
            .iter()
            .map(|hint| (hint.channel_id, hint.name.clone()))
            .collect();
        self.placed = hints
            .iter()
            .filter_map(|hint| Some((hint.channel_id, hint.category?)))
            .collect();
    }

    /// The topic and the category of `channel`: from the catalogue for a public
    /// one, from its `meta` for a private one. `None` while neither was read.
    #[must_use]
    pub fn placing_of(&self, channel: Id<Channel>) -> Option<ChannelPlacing> {
        let mut listed = self.catalogues.values().flat_map(|c| &c.channels);
        match listed.find(|e| e.channel_id == channel) {
            Some(entry) => Some(ChannelPlacing {
                topic: entry.topic.clone(),
                category: entry.category,
            }),
            None => self.placings.get(&channel).cloned(),
        }
    }

    /// The topic the header shows under the name of `channel`, if any
    /// (`MURMURE-778`).
    pub fn topic_of(
        &self,
        channel: Id<Channel>,
    ) -> Option<ambre_core::Validated<ambre_bus::ChannelTopic>> {
        self.placing_of(channel)?.topic
    }

    /// The category of the space `space` the private channel `channel` shows
    /// in (`MURMURE-994`). `None` sends it to the private channels: it has no
    /// category, or its space holds no such one any more.
    pub(super) fn private_category(
        &self,
        space: Id<Space>,
        channel: Id<Channel>,
    ) -> Option<Id<Category>> {
        let named = match self.placings.get(&channel) {
            Some(placing) => placing.category,
            None => self.placed.get(&channel).copied(),
        }?;
        let held = &self.catalogues.get(&space)?.categories;
        held.iter().any(|c| c.id == named).then_some(named)
    }

    /// The private channels of `space` that show in one of its categories.
    pub(super) fn private_in(&self, space: Id<Space>, category: Id<Category>) -> Vec<Id<Channel>> {
        self.members
            .iter()
            .filter(|m| m.place == ChannelPlace::Private(space))
            .map(|m| m.channel_id)
            .filter(|&channel| self.private_category(space, channel) == Some(category))
            .collect()
    }

    /// The categories of `space`, in the order the sidebar draws them.
    #[must_use]
    pub fn categories_of(&self, space: Id<Space>) -> Vec<CategoryView> {
        let mut categories = self
            .catalogues
            .get(&space)
            .map(|c| c.categories.clone())
            .unwrap_or_default();
        ambre_core::order::sort_by_key_then_id(&mut categories, |c| (c.position, c.id));
        categories
    }

    /// The rank after every category of `space`, for a new one to come last.
    pub fn next_category(&self, space: Id<Space>) -> Rank<CatalogPosition> {
        let last = self.categories_of(space).last().map(|c| c.position);
        last.map_or(Rank::FIRST, Rank::next)
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "placing_tests.rs"]
mod tests;
