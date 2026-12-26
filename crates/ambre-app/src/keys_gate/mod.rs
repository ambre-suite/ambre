// ambre-app/src/keys_gate/mod.rs
// ============================================================================

/// The faces a provider account shows before its list, and how the person arrives.
mod faces;
/// The view of the keys gate: its two faces, their fields and their refusals.
#[cfg(target_arch = "wasm32")]
mod view;

pub(crate) use faces::{Arrival, Exit, KeysFace};
#[cfg(target_arch = "wasm32")]
pub(crate) use view::{GateRefusal, KeysGate, SetupStep, keys_gate_view, step};
