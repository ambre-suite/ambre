use super::*;

/// Every Chrome of the belt names English, the screenshots included. The
/// page formats a time in the locale of the browser, and the shots compare
/// it with the `en-US` words of the mockups (`CHROME-396`).
#[test]
fn every_chrome_names_english() {
    let caps = chrome_capabilities(Path::new("/tmp"));
    let options = &caps["capabilities"]["alwaysMatch"]["goog:chromeOptions"];
    let args: Vec<&str> = options["args"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    assert!(args.contains(&"--lang=en-US"), "the switches {args:?}");
    assert_eq!(options["prefs"]["intl.accept_languages"], "en-US");
}

/// A browser that dies says why on a line of its own, which no console read
/// takes. The driver keeps the last ones alone.
#[test]
fn the_last_lines_of_a_browser_are_kept_apart_from_its_console() {
    let mut printed = Printed::default();
    printed.keep("console.log: ready".to_owned());
    for n in 0..=REST_LINES {
        printed.keep(format!("line {n}"));
    }
    assert_eq!(printed.console, ["console.log: ready"]);
    assert_eq!(printed.rest.len(), REST_LINES);
    assert_eq!(printed.rest.front().map(String::as_str), Some("line 1"));
}
