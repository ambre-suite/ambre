//! A day and an hour as a person reads them, in their zone and their language.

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
    Some(date.to_locale_date_string(tag(), &options).into())
}

/// The day of `at` as the title of a group of rows: Today, Yesterday, then
/// 18 December.
pub fn day_title<C: ambre_core::TimeBase<Unit = ambre_core::Ms>>(at: Instant<C>) -> String {
    let Some(day) = day_of(at) else {
        return ambre_commands::tr!("Today").to_owned();
    };
    let yesterday = js_sys::Date::new_0();
    yesterday.set_date(yesterday.get_date().saturating_sub(1));
    let date = js_sys::Date::new(&JsValue::from_f64(at.get() as f64));
    let same = date.get_full_year() == yesterday.get_full_year()
        && date.get_month() == yesterday.get_month()
        && date.get_date() == yesterday.get_date();
    if same {
        ambre_commands::tr!("Yesterday").to_owned()
    } else {
        day
    }
}

/// The hour of `at` in the reader's zone: 09:12.
pub fn hour_of<C: ambre_core::TimeBase<Unit = ambre_core::Ms>>(at: Instant<C>) -> String {
    let date = js_sys::Date::new(&JsValue::from_f64(at.get() as f64));
    let options = js_sys::Object::new();
    for key in ["hour", "minute"] {
        let _ = js_sys::Reflect::set(&options, &key.into(), &"2-digit".into());
    }
    date.to_locale_time_string_with_options(tag(), &options)
        .into()
}

/// The hour of `at` today, or its day: 09:12, then 18 December.
pub fn moment_of<C: ambre_core::TimeBase<Unit = ambre_core::Ms>>(at: Instant<C>) -> String {
    day_of(at).unwrap_or_else(|| hour_of(at))
}

/// The language tag the browser writes a date in.
fn tag() -> &'static str {
    match crate::language() {
        ambre_commands::Locale::En => "en-GB",
        ambre_commands::Locale::Fr => "fr",
    }
}
