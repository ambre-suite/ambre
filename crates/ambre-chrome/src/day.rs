//! A day as a person reads it, in their zone and their language.

use ambre_core::Instant;
use leptos::wasm_bindgen::JsValue;

/// The day of `at` in the reader's zone and the interface language, with its
/// year when it is not this one. `None` for today.
pub fn day_of<C: ambre_core::TimeBase<Unit = ambre_core::Ms>>(at: Instant<C>) -> Option<String> {
    let now = js_sys::Date::new_0();
    let date = js_sys::Date::new(&JsValue::from_f64(at.get() as f64));
    let same_year = date.get_full_year() == now.get_full_year();
    if same_year && date.get_month() == now.get_month() && date.get_date() == now.get_date() {
        return None;
    }
    let options = js_sys::Object::new();
    let year = (!same_year).then_some(("year", "numeric"));
    for (key, value) in [("day", "numeric"), ("month", "long")]
        .into_iter()
        .chain(year)
    {
        let _ = js_sys::Reflect::set(&options, &key.into(), &value.into());
    }
    let tag = match crate::language() {
        ambre_commands::Locale::En => "en-GB",
        ambre_commands::Locale::Fr => "fr",
    };
    Some(date.to_locale_date_string(tag, &options).into())
}
