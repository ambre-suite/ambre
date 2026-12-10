//! The simulation of a call: the impairment of a link, synthetic participants, and the
//! network that joins them to the SFU core.

/// The real browsers of the load run.
mod browsers;
/// The synthetic participants.
pub(crate) mod client;
/// The impairment of a link.
pub(crate) mod impair;
/// The load run of a call, in real time.
mod load;
/// The network that joins the participants to the SFU core.
mod net;
/// The guard of one path per seed.
#[cfg(test)]
mod paths;
/// The impairment relay over real UDP.
mod udp;

/// The runs of the simulation.
#[cfg(test)]
mod tests;

pub(crate) use impair::Seeded;
