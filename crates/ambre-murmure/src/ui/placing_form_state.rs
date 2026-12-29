//! The form state of the dialog that gives a channel its topic and its category
//! (the Murmure channels spec, `CHROME-693`).
//!
//! An empty topic is an answer: the channel then shows none. A new category is
//! offered for a public channel alone, since the whole space reads its name.
//! The view is `chrome::placing`.

use crate::message::{CategoryView, ChannelPlacing};
use ambre_bus::ChannelTopic;
use ambre_core::id::{Category, Channel, Id, Space};
use ambre_core::{Name, Validated, Visibility};

/// The channel the dialog is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target {
    pub channel: Id<Channel>,
    pub space: Id<Space>,
    pub visibility: Visibility,
}

/// One choice of the list of categories.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pick {
    Held(Id<Category>),
    /// The channel shows outside every category.
    #[default]
    Outside,
    /// A category the form names, and creates.
    New,
}

/// What the dialog decides from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    /// The channel to place, `None` while the dialog is closed.
    target: Option<Target>,
    /// The categories of the space, in the order of the sidebar.
    held: Vec<CategoryView>,
    topic: String,
    pick: Pick,
    /// The name of the category to create.
    named: String,
}

/// What happened to the dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Msg {
    /// The row of the menu was pressed. `placing` is what the channel has.
    Opened {
        target: Target,
        placing: ChannelPlacing,
        held: Vec<CategoryView>,
    },
    TopicTyped(String),
    Picked(Pick),
    CategoryTyped(String),
    /// The form was submitted. The view mints `category`, for a new one.
    Submitted {
        category: Id<Category>,
    },
    /// Cancel, Escape or the backdrop.
    Dismissed,
}

/// What the view does outside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Write both, after the creation of the category `new`.
    Place {
        target: Target,
        placing: ChannelPlacing,
        new: Option<(Id<Category>, Validated<Name>)>,
    },
}

impl State {
    /// Take `msg` in, and answer what the view does outside.
    pub fn update(&mut self, msg: Msg) -> Option<Ask> {
        match msg {
            Msg::Opened {
                target,
                placing,
                held,
            } => {
                let pick = placing
                    .category
                    .filter(|id| held.iter().any(|c| c.id == *id))
                    .map_or(Pick::Outside, Pick::Held);
                *self = Self {
                    target: Some(target),
                    held,
                    topic: placing
                        .topic
                        .map(Validated::into_string)
                        .unwrap_or_default(),
                    pick,
                    named: String::new(),
                };
                None
            }
            Msg::TopicTyped(text) => {
                self.topic = text;
                None
            }
            Msg::Picked(pick) => {
                if self.choices().contains(&pick) {
                    self.pick = pick;
                }
                None
            }
            Msg::CategoryTyped(text) => {
                self.named = text;
                None
            }
            Msg::Submitted { category } => {
                let target = self.target?;
                let topic = self.typed_topic().ok()?;
                let (category, new) = match self.pick {
                    Pick::Held(id) => (Some(id), None),
                    Pick::Outside => (None, None),
                    Pick::New => (Some(category), Some((category, self.new_name()?))),
                };
                *self = Self::default();
                Some(Ask::Place {
                    target,
                    placing: ChannelPlacing { topic, category },
                    new,
                })
            }
            Msg::Dismissed => {
                *self = Self::default();
                None
            }
        }
    }

    /// The channel to place, `None` while the dialog is closed.
    #[must_use]
    pub fn target(&self) -> Option<Target> {
        self.target
    }

    #[must_use]
    pub fn topic(&self) -> &str {
        &self.topic
    }

    #[must_use]
    pub fn pick(&self) -> Pick {
        self.pick
    }

    #[must_use]
    pub fn named(&self) -> &str {
        &self.named
    }

    /// The categories of the space.
    #[must_use]
    pub fn held(&self) -> &[CategoryView] {
        &self.held
    }

    /// The choices of the list, in the order it shows them.
    #[must_use]
    pub fn choices(&self) -> Vec<Pick> {
        let mut choices: Vec<Pick> = self.held.iter().map(|c| Pick::Held(c.id)).collect();
        choices.push(Pick::Outside);
        if self
            .target
            .is_some_and(|t| t.visibility == Visibility::Public)
        {
            choices.push(Pick::New);
        }
        choices
    }

    /// Whether the topic passes its budget (`MURMURE-999`).
    #[must_use]
    pub fn is_too_long(&self) -> bool {
        self.typed_topic().is_err()
    }

    /// Whether Save does something: the texts fit, and a new category has a
    /// name.
    #[must_use]
    pub fn can_submit(&self) -> bool {
        !self.is_too_long() && (self.pick != Pick::New || self.new_name().is_some())
    }

    fn typed_topic(&self) -> Result<Option<Validated<ChannelTopic>>, &'static str> {
        match self.topic.trim() {
            "" => Ok(None),
            text => Validated::<ChannelTopic>::parse(text).map(Some),
        }
    }

    fn new_name(&self) -> Option<Validated<Name>> {
        let name = Validated::<Name>::parse(self.named.trim()).ok()?;
        (!name.as_str().is_empty()).then_some(name)
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "placing_form_state_tests.rs"]
mod tests;
