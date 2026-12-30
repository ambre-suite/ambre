//! The ids of the panel. The page of each application lists its own controls
//! (`ARCH-154`), so each one names them.

use ambre_commands::Property;
use ambre_core::{PanelSections, Properties, StaticKey};

/// The sections and the properties of the panel of one application.
#[derive(Clone, Copy)]
pub struct ChartIds {
    pub kind_section: StaticKey<PanelSections>,
    pub data_section: StaticKey<PanelSections>,
    pub look_section: StaticKey<PanelSections>,
    pub axes_section: StaticKey<PanelSections>,
    pub said_section: StaticKey<PanelSections>,
    pub kind: StaticKey<Properties>,
    pub stacking: StaticKey<Properties>,
    pub series: StaticKey<Properties>,
    pub empty: StaticKey<Properties>,
    pub title: StaticKey<Properties>,
    pub legend: StaticKey<Properties>,
    pub labels: StaticKey<Properties>,
    pub gap: StaticKey<Properties>,
    pub markers: StaticKey<Properties>,
    pub smooth: StaticKey<Properties>,
    pub axis: StaticKey<Properties>,
    pub axis_format: StaticKey<Properties>,
    pub grid: StaticKey<Properties>,
    pub days: StaticKey<Properties>,
    pub order: StaticKey<Properties>,
    pub description: StaticKey<Properties>,
    /// The table that describes each of them.
    pub properties: &'static [Property],
}

impl ChartIds {
    /// The description of `id`, `None` for an id the table lacks.
    #[must_use]
    pub fn property(&self, id: StaticKey<Properties>) -> Option<&'static Property> {
        self.properties.iter().find(|property| property.id == id)
    }

    /// The words of `id` in the language of the interface.
    #[must_use]
    pub fn words(&self, id: StaticKey<Properties>) -> &'static str {
        self.property(id)
            .map_or("", |property| ambre_commands::shown(&property.title))
    }
}
