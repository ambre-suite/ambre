//! What a read met that the model does not hold.

use ambre_chart::ChartLoss;

/// The losses of one part, each once, in the order they were met.
#[derive(Default)]
pub(crate) struct Losses {
    pub(crate) met: Vec<ChartLoss>,
}

impl Losses {
    pub(crate) fn meet(&mut self, loss: ChartLoss) {
        if !self.met.contains(&loss) {
            self.met.push(loss);
        }
    }
}
