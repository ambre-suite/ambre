use serde_json::json;

use crate::page::{BOOT, Page, STEP, drag, key};
use crate::prose::tests::chord;

/// The address of the open document.
async fn address(page: &Page) -> String {
    let at = page
        .browser
        .script("return location.pathname;", json!([]))
        .await;
    at.as_str().expect("an address").to_owned()
}

/// Opens `path` in place, as a row of the home does, and answers whether
/// the loading screen stood over the page before the next frame.
async fn open_in_place(page: &Page, path: &str) -> bool {
    page.browser
        .script(
            &format!(
                "history.pushState({{}}, '', {}); \
                 window.dispatchEvent(new PopStateEvent('popstate')); \
                 return new Promise(done => {{ \
                   const turn = new MessageChannel(); \
                   turn.port1.onmessage = () => \
                     done(!!document.querySelector('.ambre-doc-loading')); \
                   turn.port2.postMessage(0); \
                 }});",
                json!(path)
            ),
            json!([]),
        )
        .await
        == json!(true)
}

/// Whether the loading screen covers the page.
async fn loading(page: &Page) -> bool {
    page.browser
        .script(
            "return !!document.querySelector('.ambre-doc-loading');",
            json!([]),
        )
        .await
        == json!(true)
}

/// Waits until `body`, a JavaScript condition, holds on the page.
async fn until(page: &Page, what: &str, body: &str) {
    page.browser
        .wait_for(what, &format!("return {body};"), STEP)
        .await;
}

/// Waits until the document holds `text`, in this order. A text document
/// reads its count, then the text a copy of the whole writes. The selection
/// that copy leaves goes with the next open. A sheet reads the text of its
/// cell.
async fn holds(page: &Page, what: &str, kind: &str, text: &str) {
    if kind != "prose" {
        let shown = "document.querySelector('#ambre-formula-input')?.value";
        return until(page, what, &format!("{shown} === {}", json!(text))).await;
    }
    let count = format!(
        "[...document.querySelectorAll('.ambre-statusbar .stat')] \
           .some(s => s.textContent === '{} characters')",
        text.chars().count()
    );
    until(page, what, &count).await;
    page.browser
        .script(
            "window.beltText = null; \
             if (!window.beltReads) { \
               window.beltReads = true; \
               const write = navigator.clipboard.write.bind(navigator.clipboard); \
               navigator.clipboard.write = items => { \
                 items[0].getType('text/plain').then(b => b.text()) \
                   .then(text => window.beltText = text); \
                 return write(items); }; }",
            json!([]),
        )
        .await;
    chord(page, &["\u{E009}"], "a").await;
    chord(page, &["\u{E009}"], "c").await;
    until(page, what, "window.beltText !== null").await;
    let held = page
        .browser
        .script("return window.beltText.trim();", json!([]))
        .await;
    assert_eq!(held, json!(text), "{what}");
}

/// Holds the open of a document that exists, then lets it land.
///
/// Under the loading screen nothing typed reaches a document. Once it
/// leaves, the first press and the letters right behind it all land.
async fn a_slow_open(kind: &str, first_place: (f64, f64)) {
    let page = Page::new_document(kind).await;
    page.press_and_type(first_place, "kept").await;
    holds(&page, "the first text", kind, "kept").await;
    if kind == "trame" {
        page.browser.perform(json!([key("\u{E007}")])).await;
    }
    let first = address(&page).await;
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    page.open_new(kind).await;
    let second = address(&page).await;
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;

    let relay = page.relay();
    relay.pause();
    assert!(
        open_in_place(&page, &first).await,
        "the screen rises with the address"
    );
    page.press_and_type(first_place, "lost").await;
    page.browser.perform(json!([key("\u{E017}")])).await;
    page.browser.perform(json!([key("\u{E007}")])).await;
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    assert!(loading(&page).await, "the open is held");
    relay.resume();

    page.browser
        .wait_for(
            "the document, with the focus in its text field",
            "return !document.querySelector('.ambre-doc-loading') \
               && document.activeElement?.className === 'ambre-input';",
            BOOT,
        )
        .await;
    if kind == "trame" {
        // The cell the user pressed shows what it held.
        let (ox, oy) = page.canvas_origin().await;
        let p = (ox + first_place.0, oy + first_place.1);
        page.browser.perform(json!([drag(p, p, 0)])).await;
    }
    holds(&page, "the text as it was", kind, "kept").await;

    // The former document took none of it either.
    let _ = open_in_place(&page, &second).await;
    page.wait_canvas().await;
    page.press_and_type(first_place, "new").await;
    holds(&page, "each letter behind the press", kind, "new").await;
}

/// `CHROME-672`, `CHROME-673`, `CHROME-674`, `CHROME-675`: a page opened in
/// place looks ready only once it is, and then loses no letter.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_slow_open_of_a_page_loses_no_letter_and_writes_none() {
    a_slow_open("prose", (300.0, 200.0)).await;
}

/// `CHROME-672`, `CHROME-673`, `CHROME-674`, `CHROME-675`: the same in a
/// sheet, where a letter replayed would overwrite a cell nobody saw.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_slow_open_of_a_sheet_loses_no_letter_and_writes_none() {
    a_slow_open("trame", (120.0, 60.0)).await;
}

/// `CHROME-703`: a document that holds text opens with the
/// caret at its start. The letters typed as soon as it shows land there with
/// no press before them, and a reload reads them. The text field holds the
/// focus, and asks for no on-screen keyboard before a press.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn an_opened_page_takes_its_first_letters_at_its_start() {
    let page = Page::new_document("prose").await;
    page.press_and_type((300.0, 200.0), "kept").await;
    holds(&page, "the first text", "prose", "kept").await;
    let quiet = "document.activeElement?.className === 'ambre-input' \
                 && document.activeElement.getAttribute('inputmode') === 'none'";

    // The page loads anew: from its address, then from the home in place.
    page.reopen().await;
    until(&page, "the field with no keyboard", quiet).await;
    page.type_keys("one ").await;
    holds(&page, "the letters", "prose", "one kept").await;
    page.reopen().await;
    page.wait_announced("Paragraph, one kept").await;

    let address = address(&page).await;
    let _ = open_in_place(&page, "/").await;
    until(&page, "the home", "!!document.querySelector('.ambre-home')").await;
    let _ = open_in_place(&page, &address).await;
    page.wait_canvas().await;
    until(
        &page,
        "the page",
        &format!("!document.querySelector('.ambre-doc-loading') && {quiet}"),
    )
    .await;
    page.type_keys("two ").await;
    holds(&page, "the letters", "prose", "two one kept").await;
    page.reopen().await;
    page.wait_announced("Paragraph, two one kept").await;
    page.press_and_type((300.0, 200.0), "s").await;
    until(
        &page,
        "a field that asks for a keyboard",
        &format!("!({quiet})"),
    )
    .await;
}

/// `CHROME-676`: the letters typed while a new document opens
/// land at its start, in order, with no press before them. Its open is held until they are all typed.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_new_document_keeps_the_letters_typed_while_it_opens() {
    let page = Page::new_document("prose").await;
    let relay = page.relay();
    page.browser
        .script(
            "history.pushState({}, '', '/'); \
             window.dispatchEvent(new PopStateEvent('popstate'));",
            json!([]),
        )
        .await;
    until(&page, "the home", "!!document.querySelector('.ambre-home')").await;
    // One letter comes in the task right after the address changes, before
    // any frame reads the new address.
    page.browser
        .script(
            "const push = history.pushState.bind(history); \
             history.pushState = (...args) => { \
               push(...args); \
               if (!location.pathname.startsWith('/prose/')) return; \
               const turn = new MessageChannel(); \
               turn.port1.onmessage = () => { \
                 const pipe = document.querySelector('.ambre-input'); \
                 pipe.value = 'A'; \
                 pipe.dispatchEvent(new InputEvent('input', \
                   { data: 'A', inputType: 'insertText', bubbles: true })); \
               }; \
               turn.port2.postMessage(0); \
             };",
            json!([]),
        )
        .await;
    relay.pause();
    until(
        &page,
        "the creation control",
        "(() => { const o = [...document.querySelectorAll('.ambre-home-create-btn, .ambre-home-kind')] \
           .find(e => e.dataset.kind === 'prose'); o?.click(); return !!o; })()",
    )
    .await;
    until(
        &page,
        "the new document, still opening",
        "location.pathname.startsWith('/prose/') \
           && !!document.querySelector('.ambre-doc-loading') \
           && document.activeElement?.className === 'ambre-input'",
    )
    .await;
    page.type_keys("Hello").await;
    page.browser.perform(json!([key("\u{E003}")])).await;
    page.type_keys("p me").await;
    assert!(loading(&page).await, "the open is held");
    relay.resume();
    page.wait_canvas().await;
    // The key that erased kept its place in the order.
    holds(&page, "the letters", "prose", "AHellp me").await;
}

/// `CHROME-692`: a name typed in the development panel, then Enter, opens
/// the list of that name on the page that is already there.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_name_typed_in_the_development_panel_signs_in_with_no_reload() {
    let page = Page::home(std::sync::Arc::new(crate::relay::Relay::start().await)).await;
    let field = "document.querySelector('.ambre-signin-input')";
    page.browser
        .wait_for("the sign-in field", &format!("return !!{field};"), BOOT)
        .await;
    // A reload would drop the mark. The field starts on a name of its own.
    let at = page
        .browser
        .script(
            &format!(
                "window.beltMark = true; {field}.value = ''; \
                 {field}.dispatchEvent(new Event('input', {{ bubbles: true }})); \
                 const r = {field}.getBoundingClientRect(); \
                 return [r.left + r.width / 2, r.top + r.height / 2];"
            ),
            json!([]),
        )
        .await;
    let at = (at[0].as_f64().expect("x"), at[1].as_f64().expect("y"));
    page.browser.perform(json!([drag(at, at, 0)])).await;
    let name = format!("belt-{}", uuid::Uuid::new_v4());
    page.type_keys(&name).await;
    page.browser.perform(json!([key("\u{E007}")])).await;
    until(
        &page,
        "the list, on the same page",
        "window.beltMark === true && !!document.querySelector('.ambre-home')",
    )
    .await;
}

/// `CHROME-750`, `CHROME-751`: the home shows a sheet view, so a page created
/// there loads the browser page again. The letters typed on the page that
/// loads land at the start of the document. One typed on the page that left is
/// lost, and the user is told.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_new_document_of_another_kind_keeps_the_letters_typed_while_it_opens() {
    let relay = std::sync::Arc::new(crate::relay::Relay::start().await);
    let page = Page::home(relay).await;
    page.sign_in(&format!("belt-{}", uuid::Uuid::new_v4()))
        .await;
    until(&page, "the home", "!!document.querySelector('.ambre-home')").await;
    page.browser
        .script(
            "window.addEventListener('pagehide', () => { \
               const pipe = document.querySelector('.ambre-input'); \
               pipe.value = 'Z'; \
               pipe.dispatchEvent(new InputEvent('input', \
                 { data: 'Z', inputType: 'insertText', bubbles: true })); \
             }); \
             window.beltOldPage = true;",
            json!([]),
        )
        .await;
    page.relay().pause();
    until(
        &page,
        "the creation control",
        "(() => { const o = [...document.querySelectorAll('.ambre-home-create-btn, .ambre-home-kind')] \
           .find(e => e.dataset.kind === 'prose'); o?.click(); return !!o; })()",
    )
    .await;
    until(
        &page,
        "the new page, still opening, with the focus in its text field",
        "!window.beltOldPage && location.pathname.startsWith('/prose/') \
           && !!document.querySelector('.ambre-doc-loading') \
           && document.activeElement?.className === 'ambre-input'",
    )
    .await;
    page.type_keys("Hello").await;
    assert!(loading(&page).await, "the open is held");
    page.relay().resume();
    page.wait_canvas().await;
    page.wait_toast("was not kept").await;
    holds(&page, "the letters", "prose", "Hello").await;
}

/// `UI-THREAD-096`, `UI-THREAD-097`: the page asks once, at its boot, whether
/// it runs on a Mac. There, Option with Left goes by word and Command with
/// Left to the start of the line. Off a Mac, Ctrl goes by word.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn the_keyboard_of_a_mac_is_read_at_the_boot() {
    const CTRL: &str = "\u{E009}";
    const OPTION: &str = "\u{E00A}";
    const COMMAND: &str = "\u{E03D}";
    const LEFT: &str = "\u{E012}";
    const BACKSPACE: &str = "\u{E003}";
    let held = |with: &str, press: &str| {
        json!([
            { "type": "keyDown", "value": with },
            { "type": "keyDown", "value": press },
            { "type": "keyUp", "value": press },
            { "type": "keyUp", "value": with },
        ])
    };
    let act = |with: &str, press: &str| json!([{ "type": "key", "id": "keyboard", "actions": held(with, press) }]);
    let relay = std::sync::Arc::new(crate::relay::Relay::start().await);
    for mac in [false, true] {
        let page = Page::home(relay.clone()).await;
        let platform = if mac { "MacIntel" } else { "Linux x86_64" };
        page.browser
            .preload(&format!(
                "Object.defineProperty(Navigator.prototype, 'platform', {{ get: () => '{platform}' }});"
            ))
            .await;
        page.sign_in(&format!("belt-{}", uuid::Uuid::new_v4()))
            .await;
        page.create_new("prose").await;
        page.wait_canvas().await;
        page.type_keys("one two three").await;
        if mac {
            page.browser.perform(act(OPTION, LEFT)).await;
            page.type_keys("b ").await;
            page.browser.perform(act(COMMAND, LEFT)).await;
            page.type_keys("a ").await;
            holds(&page, "Option, then Command", "prose", "a one two b three").await;
        } else {
            page.browser.perform(act(CTRL, LEFT)).await;
            page.type_keys("b ").await;
            page.browser.perform(act(OPTION, BACKSPACE)).await;
            holds(&page, "Ctrl, then Alt", "prose", "one two b three").await;
        }
    }
}
