//! The Murmure screenshots beside the mockup. The seed writes the space of the Murmure calls
//! mockup under `research/mockups` through the belt relay, as five people write it. The shots
//! then put each state of the app beside the render of that state in the mockup.
//!
//! The seed signs five members in, each in a browser of its own. The user creates the space
//! and its channels, and invites the four others. Each member then writes, reacts and replies
//! through the page, as a person does. Lea starts a call in `#design`, and two members join it.
//!
//! The recipe murmure-shots runs the seed on a database of its own, so each space shows
//! once in the user's sidebar. It then shoots each state of `#seg-state`, on each device and
//! in each theme. Each app shot lands beside the mockup render of the same state. A third
//! image sets the two side by side. A state the app cannot reach yet keeps its render. The
//! app shot beside it shows the closest state the app reaches, and its file name says so.
//!
//! The mockup draws what the app lacks: categories, a private channel and a forum. No control
//! of the app creates them, so the seed leaves them out. The shots then show the gap.
//!
//! Each state starts from one known state. The call of `#design` holds Lea, Karim and Ines,
//! and the user and Tom are out of it. No screen is shared, the call is a band, and the user
//! follows nobody. A state leaves nothing to the next one.
//!
//! Each member's browser captures a still portrait of that member as its fake camera, drawn as
//! the mockup draws the face of a camera tile. So a tile compares with the mockup, where the
//! default fake camera of Chrome draws a green test pattern.

/// The unit tests of this module.
#[cfg(test)]
#[path = "murmure_shots_tests.rs"]
pub(crate) mod tests;
