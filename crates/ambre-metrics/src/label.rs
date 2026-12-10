//! The closed sets of label values, and the unit a counter counts in.
//!
//! A label value is the spelling of a variant of a closed `enum`. So no label
//! carries a runtime value: no identifier, no address (`ZK-029`, `ZK-031`).

use ambre_core::{CountKind, DebugNames, LabelValues, MetricNames, StaticKey};

/// How many events a counter adds, or how many things a gauge holds.
pub enum Events {}

impl CountKind for Events {
    type Repr = u64;
    const NAME: StaticKey<DebugNames> = StaticKey::new("EventCount");
}

/// The closed set of values one label of a metric takes.
///
/// The implementor is a fieldless `enum`. [`Label::ALL`] lists each variant
/// once, and the metric holds one series per entry, so the count of series
/// never grows at run time.
pub trait Label: Copy + PartialEq + 'static {
    /// The name of the label, or `None` for a metric with one series and no
    /// label.
    const KEY: Option<StaticKey<MetricNames>>;
    /// Every value, each once, in the order the exposition writes them.
    const ALL: &'static [Self];
    /// The spelling of this value in the exposition.
    fn value(self) -> StaticKey<LabelValues>;
}

/// The one value of a metric that carries no label.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Whole {
    /// The one series.
    All,
}

impl Label for Whole {
    const KEY: Option<StaticKey<MetricNames>> = None;
    const ALL: &'static [Self] = &[Self::All];
    fn value(self) -> StaticKey<LabelValues> {
        StaticKey::new("")
    }
}
