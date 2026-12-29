// ambre-chrome/src/controls.rs
// ============================================================================
// The control primitives of the chrome (`ambre-spec-shell.md` section 2, the
// visual system). Each one draws one control at a height of the control
// scale, with the focus ring and the colours of the design tokens.
//
//   IconButton:  an icon in a box of one size, a tooltip with its name,
//                which a long press of a touch shows too (`tip`).
//   Select:      a styled list of choices, operable from the keyboard.
//   SegmentBar:  a row of exclusive choices on one track.
//   Stepper:     a number, its unit, and two steppers in one field.
//   ColorSwatch: a square of one colour that reports a press.
//   Slider:      a track of the accent, whose drag leaves as one write.
//
// None is generic. A choice is named by its place, so one copy of each
// control serves every value type. The property shims of `kit` map a value
// to its place and back. A generic control would compile once per type, and
// the main wasm is near its ceiling (`ambre-spec-budgets.md` section 5).
//
// Each control erases its view type with `into_any`. A typed view nests into
// the view type of every caller. Each caller then compiles its own build,
// rebuild and drop of the control: 82 KB of Main on 2026-11-24.
//
// Every control prevents the default of `mousedown`. A control that takes the
// focus would steal it from the canvas text pipe (the format bar hazard). The
// keyboard still reaches each one through Tab.
// ============================================================================

/// The icon button and its tooltip.
mod icon_button;
/// The segment bar, the stepper, the swatch and the slider.
mod inputs;
/// The size and the look a control takes, and the place of a choice.
mod kinds;
/// Where a control's tooltip or list hangs, in the viewport.
mod place;
/// The styled list of choices.
mod select;
/// The switch of a setting that is on or off.
mod switch;

pub use icon_button::IconButton;
pub use inputs::{ColorSwatch, Readout, SegmentBar, Slider, Stepper};
pub use kinds::{ChoiceLook, ChoiceRow, ChoiceView, ControlSize, IconLook, TabStop};
pub(crate) use place::fixed_origin;
pub use select::Select;
pub use switch::Switch;

/// The unit tests of this module.
#[cfg(test)]
mod tests;
