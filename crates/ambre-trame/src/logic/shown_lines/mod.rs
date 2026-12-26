//! The lines the view shows, while a peer's change is on its way to it
//! (`trame-cell-editing`, `TRAME-UI-282`).

/// The commands that name a position, read on the lines their author saw.
mod commands;
/// What a view shows of the lines, and what is kept until it confirms.
mod layouts;
/// The lines of one sheet in one order.
mod order;
/// The runs a peer's change cut an axis into.
mod runs;
/// The bound on the orders kept, and the changes one event cannot tell.
#[cfg(test)]
mod tests;

pub(super) use layouts::ShownLines;
pub(super) use order::LineOrder;
