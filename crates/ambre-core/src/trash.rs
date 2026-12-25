//! The delay of the trash, which the relay applies and the home names.

use crate::{Sec, TimeSpan};

/// How long a deleted document waits in the trash before the relay erases it
/// (`ambre-spec-budgets.md` section 8, `SRV-459`).
pub const TRASH_DELAY: TimeSpan<Sec> = TimeSpan::<Sec>::new(30 * 24 * 3600);
