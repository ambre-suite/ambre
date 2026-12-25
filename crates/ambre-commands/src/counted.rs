//! The title that counts what a command would act on now.

use super::*;
use ambre_core::{Commands, StaticKey, Validated};

/// Reads the title a command takes from what is selected, such as
/// `Insert 3 rows above`. `None` keeps the title its description declares.
/// The application derives it beside its command table, and the menu, the
/// palette and the panel all read the one (`UI-THREAD-036`).
pub type CountedTitle<'a> = &'a dyn Fn(StaticKey<Commands>) -> Option<Validated<CommandTitle>>;
