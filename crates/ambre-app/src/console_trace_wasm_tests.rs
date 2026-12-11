use js_sys::{Array, Function, Reflect};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::wasm_bindgen_test;

use super::{Build, ConsoleTrace, ORIGIN_STYLE, TEXT_STYLE};

fn global(name: &str) -> JsValue {
    Reflect::get(&js_sys::global(), &name.into()).unwrap_or(JsValue::UNDEFINED)
}

#[wasm_bindgen_test]
fn a_printed_line_reaches_console_log_with_its_three_styles() {
    let console = global("console");
    let original = Reflect::get(&console, &"log".into()).unwrap();
    let calls = Array::new();
    let recorder = Function::new_with_args("...args", "this.push(args)").bind0(&calls);
    Reflect::set(&console, &"log".into(), &recorder).unwrap();
    tracing::subscriber::with_default(ConsoleTrace::new(Build::Release), || {
        tracing::warn!(target: "ambre_x", "to the console");
    });
    Reflect::set(&console, &"log".into(), &original).unwrap();

    assert_eq!(calls.length(), 1);
    let args: Array = calls.get(0).unchecked_into();
    let arg = |i| args.get(i).as_string().unwrap_or_default();
    assert!(arg(0).starts_with("%cWARN%c "), "{}", arg(0));
    assert!(arg(0).ends_with("%c to the console"), "{}", arg(0));
    assert_eq!(arg(1), "color: orange; background: #444");
    assert_eq!(arg(2), ORIGIN_STYLE);
    assert_eq!(arg(3), TEXT_STYLE);
}

#[wasm_bindgen_test]
fn a_debug_build_leaves_its_measure_in_the_browser_profile() {
    let label = format!("INFO {} profiled", module_path!());
    tracing::subscriber::with_default(ConsoleTrace::new(Build::Debug), || {
        tracing::info!(target: "ambre_x", "profiled");
    });
    let performance = global("performance");
    let by_name: Function = Reflect::get(&performance, &"getEntriesByName".into())
        .unwrap()
        .unchecked_into();
    let entries: Array = by_name
        .call1(&performance, &label.as_str().into())
        .unwrap()
        .unchecked_into();
    assert_eq!(entries.length(), 1);
}
