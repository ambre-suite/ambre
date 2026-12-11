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
