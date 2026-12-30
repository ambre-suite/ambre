use std::sync::Arc;

use serde_json::{Value, json};

use crate::page::{Page, STEP, drag};
use crate::relay::Relay;

#[cfg(test)]
#[path = "prose_leave_tests.rs"]
pub(crate) mod leave;

/// The WebDriver codes of the keys these tests press.
const ENTER: &str = "\u{E007}";
const BACKSPACE: &str = "\u{E003}";
const DELETE: &str = "\u{E017}";
const TAB: &str = "\u{E004}";
const ESCAPE: &str = "\u{E00C}";
const SHIFT: &str = "\u{E008}";
const CONTROL: &str = "\u{E009}";
const HOME: &str = "\u{E011}";
const END: &str = "\u{E010}";
const LEFT: &str = "\u{E012}";
const UP: &str = "\u{E013}";
const DOWN: &str = "\u{E015}";

/// Puts the caret in the document and types `text`, one key at a time.
pub(crate) async fn write(page: &Page, text: &str) {
    click_page(page).await;
    type_text(page, text).await;
}

/// Clicks the page, which puts the caret in the text and the keyboard
/// focus on the input pipe.
pub(crate) async fn click_page(page: &Page) {
    let (ox, oy) = page.canvas_origin().await;
    let p = (ox + 300.0, oy + 200.0);
    page.browser.perform(json!([drag(p, p, 0)])).await;
}

/// Types `text` at the caret, one key at a time.
pub(crate) async fn type_text(page: &Page, text: &str) {
    let keys: Vec<String> = text.chars().map(String::from).collect();
    press(page, &keys.iter().map(String::as_str).collect::<Vec<_>>()).await;
}

/// Presses and releases each of `keys` in turn: a character or a key code.
pub(crate) async fn press(page: &Page, keys: &[&str]) {
    let actions: Vec<Value> = keys
        .iter()
        .flat_map(|k| {
            [
                json!({ "type": "keyDown", "value": k }),
                json!({ "type": "keyUp", "value": k }),
            ]
        })
        .collect();
    page.browser
        .perform(json!([{ "type": "key", "id": "keyboard", "actions": actions }]))
        .await;
}

/// Presses `key` while `held` stays down, such as `Ctrl+Shift+Z`.
pub(crate) async fn chord(page: &Page, held: &[&str], key: &str) {
    let down = held
        .iter()
        .map(|k| json!({ "type": "keyDown", "value": k }));
    let up = held
        .iter()
        .rev()
        .map(|k| json!({ "type": "keyUp", "value": k }));
    let actions: Vec<Value> = down
        .chain([
            json!({ "type": "keyDown", "value": key }),
            json!({ "type": "keyUp", "value": key }),
        ])
        .chain(up)
        .collect();
    page.browser
        .perform(json!([{ "type": "key", "id": "keyboard", "actions": actions }]))
        .await;
}

/// Takes the document out as Markdown and answers its text.
async fn export_markdown(page: &Page) -> String {
    page.command("Export to Markdown (.md)").await;
    let (_, bytes) = page.download().await;
    String::from_utf8(bytes).expect("Markdown is text")
}

/// Exports until the Markdown holds every one of `parts`, and answers it.
/// A peer's change reaches the document a few frames after the count.
pub(crate) async fn wait_markdown(page: &Page, parts: &[&str]) -> String {
    let deadline = std::time::Instant::now() + STEP;
    loop {
        let text = export_markdown(page).await;
        if parts.iter().all(|p| text.contains(p)) {
            return text;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the Markdown {text:?} lacks one of {parts:?}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
}

/// Waits until the status bar counts `figure`, such as "17 characters".
/// The Logic thread sends the count of the document it holds, so the
/// figure says that a typed or loaded text has reached it.
pub(crate) async fn wait_counted(page: &Page, figure: &str) {
    let figure = Value::String(figure.to_owned());
    page.browser
        .wait_for(
            &format!("the count {figure}"),
            &format!(
                "return [...document.querySelectorAll('.ambre-statusbar .stat')] \
                   .some(s => s.textContent === {figure});"
            ),
            STEP,
        )
        .await;
}

/// `PROSE-IO-056`, `ARCH-122`: a Markdown export of a typed paragraph
/// lands in the browser's download directory, holding that paragraph.
/// The module writes it on the converter thread.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn a_markdown_export_reaches_the_download_directory() {
    let page = Page::new_document("prose").await;
    write(&page, "Hello from the belt").await;
    wait_counted(&page, "19 characters").await;
    page.command("Export to Markdown (.md)").await;
    let (name, bytes) = page.download().await;
    let text = String::from_utf8(bytes).expect("Markdown is text");
    assert!(name.ends_with(".md"), "{name}");
    assert!(text.contains("Hello from the belt"), "{text}");
}

/// `PROSE-IO-033`, `PDF-015`, `ARCH-124`: the File menu's PDF entry hands
/// the browser a PDF file. The Logic thread draws the pages, and the PDF
/// module writes them on the converter thread.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn a_pdf_export_reaches_the_download_directory() {
    let page = Page::new_document("prose").await;
    write(&page, "Hello from the belt").await;
    wait_counted(&page, "19 characters").await;
    page.export_with_options("Export to PDF (.pdf)").await;
    let (name, bytes) = page.download().await;
    assert!(name.ends_with(".pdf"), "{name}");
    assert!(bytes.starts_with(b"%PDF-"), "a PDF header");
}

/// `PROSE-IO-065`: a native Prose file saved in one browser opens from the
/// home screen of another as a Prose document holding the same text.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_native_prose_file_opens_from_the_home_screen() {
    let author = Page::new_document("prose").await;
    write(&author, "Carried in a file").await;
    // The save must not outrun the keys it carries.
    wait_counted(&author, "17 characters").await;
    author
        .command("Save to a file (.ambre, not encrypted)")
        .await;
    let (name, file) = author.download().await;
    assert!(name.ends_with(".ambre"), "{name}");
    drop(author);

    let reader = Page::home(Arc::new(Relay::start().await)).await;
    reader
        .sign_in(&format!("belt-{}", uuid::Uuid::new_v4()))
        .await;
    reader.arm_picker().await;
    reader
        .browser
        .script(
            "document.querySelector('.ambre-home-create-file, .ambre-home-alt-file').click();",
            json!([]),
        )
        .await;
    reader.pick(&name, "application/octet-stream", &file).await;
    reader
        .browser
        .wait_for(
            "a Prose route",
            "return location.pathname.startsWith('/prose/');",
            STEP,
        )
        .await;
    reader.wait_canvas().await;
    // A laid-out canvas is not yet a loaded file: the export waits until
    // the opened paragraph is there.
    wait_counted(&reader, "17 characters").await;

    reader.command("Export to Markdown (.md)").await;
    let (_, bytes) = reader.download().await;
    let text = String::from_utf8(bytes).expect("Markdown is text");
    assert!(text.contains("Carried in a file"), "{text}");
}

/// Records, in `window.beltClip`, the token the next copy event writes,
/// how each asynchronous clipboard write ends, and the HTML the next paste
/// event carries. Each listener runs in the capture phase of the window,
/// before the page's own, and changes nothing the browser does.
pub(crate) const RECORD_CLIPBOARD: &str = "window.beltClip = { token: null, writes: [], html: null }; \
    addEventListener('copy', e => { \
      const data = e.clipboardData; const set = data.setData.bind(data); \
      data.setData = (kind, value) => { \
        if (kind === 'application/x-ambre-token') beltClip.token = value; \
        return set(kind, value); }; }, true); \
    const write = navigator.clipboard.write.bind(navigator.clipboard); \
    navigator.clipboard.write = items => { \
      const record = { ended: null }; beltClip.writes.push(record); \
      const written = write(items); \
      written.then(() => record.ended = 'landed', e => record.ended = e.name); \
      return written; }; \
    addEventListener('paste', e => { \
      beltClip.html = e.clipboardData.getData('text/html'); }, true);";

/// `UI-THREAD-057`: Firefox refuses the `web ` types, so a Prose copy
/// carries its ownership token in its HTML alone. Firefox hands that HTML
/// back to the next paste, and the token the copy event wrote reads back
/// from it.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "firefox"),
    ignore = "Firefox alone refuses the `web ` types; run just test-browser-firefox"
)]
async fn the_token_reads_back_from_the_html_firefox_hands_back() {
    let page = Page::new_document("prose").await;
    write(&page, "Carried in the HTML").await;
    wait_counted(&page, "19 characters").await;
    page.browser.script(RECORD_CLIPBOARD, json!([])).await;

    chord(&page, &[CONTROL], "a").await;
    chord(&page, &[CONTROL], "c").await;
    // Firefox 153 refuses the first write, which carries the `web ` types,
    // and the second write lands.
    page.browser
        .wait_for(
            "a landed asynchronous clipboard write",
            "return beltClip.writes.some(w => w.ended === 'landed');",
            STEP,
        )
        .await;
    let token = page
        .browser
        .script("return beltClip.token;", json!([]))
        .await;
    let token = token.as_str().expect("the copy event wrote a token");

    chord(&page, &[CONTROL], "v").await;
    let html = page
        .browser
        .wait_for("the pasted HTML", "return beltClip.html;", STEP)
        .await;
    let html = html.as_str().unwrap_or_default();
    assert!(
        html.contains(&format!("<!--ambre-token:{token}-->")),
        "no token {token} in {html}"
    );
}

/// `PROSE-UI-183`: `Enter` splits the paragraph at the caret, and the keys
/// typed right after it land in the new paragraph. `PROSE-037`: `Backspace`
/// at the start of that paragraph joins it back onto the first.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn enter_splits_a_paragraph_and_backspace_joins_it_back() {
    let page = Page::new_document("prose").await;
    write(&page, "Helloworld").await;
    wait_counted(&page, "1 word").await;
    wait_counted(&page, "10 characters").await;

    press(&page, &[LEFT, LEFT, LEFT, LEFT, LEFT, ENTER, "N", "e", "w"]).await;
    wait_counted(&page, "2 words").await;
    wait_counted(&page, "14 characters").await;
    let text = export_markdown(&page).await;
    assert_eq!(text.trim(), "Hello\n\nNewworld", "{text}");

    // The export took the focus: a click gives it back, and the keys then
    // carry the caret to the start of the second paragraph.
    click_page(&page).await;
    chord(&page, &[CONTROL], END).await;
    press(&page, &[HOME, BACKSPACE]).await;
    wait_counted(&page, "1 word").await;
    let text = export_markdown(&page).await;
    assert_eq!(text.trim(), "HelloNewworld", "{text}");
}

/// `PROSE-FEAT-450`, `PROSE-FEAT-453`, `PROSE-UI-504`: each marker typed in
/// one batch with the text after it starts a list. A marker typed alone then
/// comes back as text with one `Ctrl+Z`.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn a_typed_marker_starts_a_list_and_one_undo_gives_it_back() {
    for (marker, drawn) in [("- ", "- milk"), ("* ", "- milk"), ("1. ", "1. milk")] {
        let page = Page::new_document("prose").await;
        write(&page, &format!("{marker}milk")).await;
        // The count reads the text alone, so the marker left it.
        wait_counted(&page, "4 characters").await;
        let text = export_markdown(&page).await;
        assert_eq!(text.trim(), drawn, "{text}");
    }

    let page = Page::new_document("prose").await;
    write(&page, "- ").await;
    // The undo waits behind the list, as any input after it.
    chord(&page, &[CONTROL], "z").await;
    wait_counted(&page, "2 characters").await;
    type_text(&page, "milk").await;
    let text = wait_markdown(&page, &["milk"]).await;
    assert_eq!(text.trim(), "\\- milk", "{text}");
}

/// Creates a letter from the home screen, which gives it the language of the
/// reader: an open by address never does. The view reads that language off a
/// layout that follows the first one. The panel then shows the inches of a
/// document in American English, so the wait reads them.
async fn create_in_english(page: &Page) {
    page.create_new("prose").await;
    click_page(page).await;
    page.browser
        .wait_for(
            "the inches of the panel",
            "return [...document.querySelectorAll('.ambre-stepper-unit')] \
               .some(u => u.textContent === 'in');",
            STEP,
        )
        .await;
}

/// `PROSE-FEAT-476`, `PROSE-FEAT-479`: the quotes and the apostrophe of an
/// English document turn curly as they are typed. One `Ctrl+Z` right after
/// gives the straight one back, and the text goes on with it.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn typed_quotes_turn_curly_and_one_undo_gives_the_key_back() {
    let page = Page::new_document("prose").await;
    create_in_english(&page).await;
    write(&page, "Say \"don't\" ").await;
    wait_counted(&page, "12 characters").await;
    let text = export_markdown(&page).await;
    assert_eq!(text.trim(), "Say \u{201c}don\u{2019}t\u{201d}", "{text}");

    create_in_english(&page).await;
    write(&page, "don'").await;
    chord(&page, &[CONTROL], "z").await;
    type_text(&page, "t go").await;
    wait_counted(&page, "8 characters").await;
    let text = export_markdown(&page).await;
    assert_eq!(text.trim(), "don't go", "{text}");
}

/// `UNDO-010`, `UNDO-011`: `Ctrl+Z` takes the last key typed back,
/// `Ctrl+Shift+Z` and `Ctrl+Y` both bring it again. Each step is read off
/// the count the Logic thread reports, so each one reached the document.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn the_history_chords_undo_and_redo_in_the_browser() {
    let page = Page::new_document("prose").await;
    write(&page, "Hello").await;
    wait_counted(&page, "5 characters").await;
    // A key typed once the run is confirmed is a step of its own.
    type_text(&page, "s").await;
    wait_counted(&page, "6 characters").await;

    chord(&page, &[CONTROL], "z").await;
    wait_counted(&page, "5 characters").await;
    chord(&page, &[CONTROL, SHIFT], "z").await;
    wait_counted(&page, "6 characters").await;
    chord(&page, &[CONTROL], "z").await;
    wait_counted(&page, "5 characters").await;
    chord(&page, &[CONTROL], "y").await;
    wait_counted(&page, "6 characters").await;
    let text = export_markdown(&page).await;
    assert_eq!(text.trim(), "Hellos", "{text}");
}

/// The `aria-pressed` value of the format bar's control named `label`, or
/// `None` while the bar is not on the page.
async fn control_pressed(page: &Page, label: &str) -> Option<String> {
    page.browser
        .script(
            "const c = document.querySelector( \
               `.ambre-format-bar [aria-label=\"${arguments[0]}\"]`); \
             return c ? c.getAttribute('aria-pressed') : null;",
            json!([label]),
        )
        .await
        .as_str()
        .map(str::to_owned)
}

/// Waits until the format bar's control `label` reads `pressed`.
async fn wait_pressed(page: &Page, label: &str, pressed: &str) {
    let deadline = std::time::Instant::now() + STEP;
    loop {
        let seen = control_pressed(page, label).await;
        if seen.as_deref() == Some(pressed) {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the {label} control reads {seen:?}, not {pressed:?}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}

/// `PROSE-UI-056`: `Ctrl+B` over a selected word bolds it, and the bar's
/// Bold control then reads pressed. A press on that control takes the
/// same mark off: the chord and the control reach one command. Each
/// state is read off the exported file too.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn a_chord_and_its_control_toggle_one_mark() {
    let page = Page::new_document("prose").await;
    write(&page, "Make this bold").await;
    wait_counted(&page, "14 characters").await;
    page.browser
        .perform(json!([{ "type": "key", "id": "keyboard", "actions": [
            { "type": "keyDown", "value": SHIFT },
            { "type": "keyDown", "value": LEFT }, { "type": "keyUp", "value": LEFT },
            { "type": "keyDown", "value": LEFT }, { "type": "keyUp", "value": LEFT },
            { "type": "keyDown", "value": LEFT }, { "type": "keyUp", "value": LEFT },
            { "type": "keyDown", "value": LEFT }, { "type": "keyUp", "value": LEFT },
            { "type": "keyUp", "value": SHIFT },
        ]}]))
        .await;
    wait_pressed(&page, "Bold", "false").await;

    chord(&page, &[CONTROL], "b").await;
    wait_pressed(&page, "Bold", "true").await;
    let text = export_markdown(&page).await;
    assert_eq!(text.trim(), "Make this **bold**", "{text}");

    page.browser
        .script(
            "document.querySelector('.ambre-format-bar [aria-label=\"Bold\"]').click();",
            json!([]),
        )
        .await;
    wait_pressed(&page, "Bold", "false").await;
    let text = export_markdown(&page).await;
    assert_eq!(text.trim(), "Make this bold", "{text}");
}

/// `PROSE-UI-533`, `PROSE-UI-535`: a press on Copy formatting over a bold
/// word turns the pointer over the page to the copy cursor. A drag over the
/// start of the line then bolds it, and the pointer goes back to the text
/// cursor. One undo takes the format back.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn a_format_copied_from_the_bar_lands_on_the_next_drag() {
    let page = Page::new_document("prose").await;
    write(&page, "Make this bold").await;
    wait_counted(&page, "14 characters").await;
    let mut keys = vec![json!({ "type": "keyDown", "value": SHIFT })];
    for _ in 0..4 {
        keys.push(json!({ "type": "keyDown", "value": LEFT }));
        keys.push(json!({ "type": "keyUp", "value": LEFT }));
    }
    keys.push(json!({ "type": "keyUp", "value": SHIFT }));
    page.browser
        .perform(json!([{ "type": "key", "id": "keyboard", "actions": keys }]))
        .await;
    wait_pressed(&page, "Bold", "false").await;
    chord(&page, &[CONTROL], "b").await;
    wait_pressed(&page, "Bold", "true").await;

    // The bar stands centred over the word, on the line the drag takes.
    let bar = page
        .browser
        .script(
            "const bar = document.querySelector('.ambre-format-bar'); \
             const r = bar.getBoundingClientRect(); \
             bar.querySelector('[aria-label=\"Copy formatting\"]').click(); \
             return [r.left + r.width / 2, r.bottom];",
            json!([]),
        )
        .await;
    let of = |i: usize| {
        bar.get(i)
            .and_then(Value::as_f64)
            .expect("the place of the bar")
    };
    let (word, line) = (of(0), of(1) + 18.0);
    wait_pressed(&page, "Copy formatting", "true").await;
    wait_cursor(&page, "copy").await;

    page.browser
        .perform(json!([drag((word - 130.0, line), (word - 50.0, line), 4)]))
        .await;
    wait_cursor(&page, "text").await;
    let text = export_markdown(&page).await;
    assert!(text.trim().starts_with("**Make"), "{text}");

    page.focus_canvas().await;
    chord(&page, &[CONTROL], "z").await;
    let text = wait_markdown(&page, &["Make this **bold**"]).await;
    assert_eq!(text.trim(), "Make this **bold**", "{text}");
}

/// `PROSE-UI-539`: the letter a Polish keyboard types with `AltGr+C` reaches
/// the document, and the copy of a format does not start. The press is the one
/// Windows reports: `Ctrl`, `Alt` and `AltGraph`. A browser on Linux types
/// nothing under `Ctrl`, even in a plain text area. So the script types the
/// letter as Windows would, and only if no listener of the page took the key.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn a_letter_typed_with_altgr_reaches_the_document() {
    let page = Page::new_document("prose").await;
    write(&page, "by").await;
    wait_counted(&page, "2 characters").await;
    let typed = page
        .browser
        .script(
            "const press = new KeyboardEvent('keydown', { key: '\\u0107', code: 'KeyC', \
             ctrlKey: true, altKey: true, modifierAltGraph: true, bubbles: true, \
             cancelable: true }); \
             return document.activeElement.dispatchEvent(press) \
             && document.execCommand('insertText', false, '\\u0107');",
            json!([]),
        )
        .await;
    assert_eq!(typed, json!(true), "a listener took the key");
    let text = wait_markdown(&page, &["by\u{107}"]).await;
    assert_eq!(text.trim(), "by\u{107}", "{text}");
    wait_cursor(&page, "text").await;
}

/// Waits until the page shows `cursor` under the pointer.
async fn wait_cursor(page: &Page, cursor: &str) {
    page.browser
        .wait_for(
            &format!("the {cursor} cursor"),
            &format!("return document.getElementById('ambre-canvas').style.cursor === '{cursor}';"),
            STEP,
        )
        .await;
}

/// `PROSE-UI-280`: a highlight picked in the panel over a selected word
/// reaches the screen. The pixels left of the caret, which sits at the
/// end of the word, turn green once the selection collapses.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn a_highlight_picked_in_the_panel_reaches_the_screen() {
    let page = Page::new_document("prose").await;
    write(&page, "Make this green").await;
    wait_counted(&page, "15 characters").await;
    let mut keys = vec![json!({ "type": "keyDown", "value": SHIFT })];
    for _ in 0..5 {
        keys.push(json!({ "type": "keyDown", "value": LEFT }));
        keys.push(json!({ "type": "keyUp", "value": LEFT }));
    }
    keys.push(json!({ "type": "keyUp", "value": SHIFT }));
    page.browser
        .perform(json!([{ "type": "key", "id": "keyboard", "actions": keys }]))
        .await;
    wait_pressed(&page, "Bold", "false").await;
    // The panel shows the text section once the selection reaches it.
    page.browser
        .wait_for(
            "the panel's highlight control",
            "const b = document.querySelector( \
               '.ambre-color button[aria-label=\"Highlight\"]'); \
             if (b) { b.click(); } return !!b;",
            STEP,
        )
        .await;
    page.browser
        .wait_for(
            "the highlight swatches",
            "const b = document.querySelector( \
               '.ambre-color-popover button[aria-label=\"#00ff00\"]'); \
             if (b) { b.click(); } return !!b;",
            STEP,
        )
        .await;
    // The write reads the selection when it leaves, so the selection
    // stays until the panel reads the new highlight back.
    page.browser
        .wait_for(
            "the highlight read back",
            "const s = document.querySelector( \
               '.ambre-color button[aria-label=\"Highlight\"] .swatch-strip'); \
             return !!s && s.style.backgroundColor === 'rgb(0, 255, 0)';",
            STEP,
        )
        .await;
    press(&page, &[END]).await;
    // The caret bar, through the input pipe the host places on it
    // (`CHROME-007`), in canvas pixels.
    let (ox, oy) = page.canvas_origin().await;
    let bar = page
        .browser
        .script(
            "const r = document.querySelector('textarea.ambre-input').getBoundingClientRect(); \
             return [r.left, r.top + r.height / 2];",
            json!([]),
        )
        .await;
    let (x, y) = (
        bar[0].as_f64().unwrap_or(0.0) - ox,
        bar[1].as_f64().unwrap_or(0.0) - oy,
    );
    let green = |[r, g, b]: [u8; 3]| g > 180 && r < 190 && b < 130;
    let deadline = std::time::Instant::now() + STEP;
    loop {
        let mut seen = Vec::new();
        for step in 1..=12 {
            seen.push(page.color_at((x - 3.0 * f64::from(step), y)).await);
        }
        if seen.iter().filter(|&&c| green(c)).count() >= 3 {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "no green left of the caret at ({x}, {y}): {seen:?}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
}

/// `CHROME-023`: the arrow keys walk the caret from paragraph to
/// paragraph, and the live region names each one the caret enters, by its
/// text. `Ctrl+Home` and a left arrow then place the keys typed after
/// them, read off the exported file.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn the_keyboard_walks_the_caret_through_the_text() {
    let page = Page::new_document("prose").await;
    write(&page, "First").await;
    press(&page, &[ENTER]).await;
    type_text(&page, "Second").await;
    wait_counted(&page, "2 words").await;
    wait_counted(&page, "12 characters").await;

    press(&page, &[UP]).await;
    page.wait_announced("Paragraph, First").await;
    press(&page, &[DOWN]).await;
    page.wait_announced("Paragraph, Second").await;
    chord(&page, &[CONTROL], HOME).await;
    page.wait_announced("Paragraph, First").await;
    type_text(&page, "1").await;
    press(&page, &[END, LEFT]).await;
    type_text(&page, "2").await;
    wait_counted(&page, "14 characters").await;
    let text = export_markdown(&page).await;
    assert_eq!(text.trim(), "1Firs2t\n\nSecond", "{text}");
}

/// `PROSE-UI-237`, `PROSE-UI-238`, `CHROME-179`, `CHROME-027`: the pointer
/// rests far from the caret. `Shift+F10` opens the page menu under the
/// caret, with the focus on Cut, its first entry. Escape closes it.
/// Over the last letter selected, the menu opens on Cut again, and Enter
/// runs it. The letter leaves the count, the menu closes, and the focus
/// returns to the input pipe each time. Over the whole text the arrows
/// reach Bold (`CHROME-214`), and Enter runs it.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn the_menu_key_opens_the_page_menu_and_runs_an_entry() {
    const F10: &str = "\u{E03A}";
    const ESCAPE: &str = "\u{E00C}";
    const ON_CUT: &str = "const a = document.activeElement; \
        return !!a && !!a.closest('.ambre-ctx-menu') && a.textContent.includes('Cut');";
    const CLOSED: &str = "const a = document.activeElement; \
        return !document.querySelector('.ambre-ctx-menu') && !!a \
          && a.matches('textarea.ambre-input');";
    let page = Page::new_document("prose").await;
    write(&page, "Hello").await;
    wait_counted(&page, "5 characters").await;
    // A key typed once the run is confirmed is a step of its own.
    type_text(&page, "s").await;
    wait_counted(&page, "6 characters").await;
    // Firefox hands an entry the pointer rests on the focus, so the
    // pointer leaves the place the menu opens at.
    page.browser
        .perform(json!([{ "type": "pointer", "id": "mouse",
            "parameters": { "pointerType": "mouse" },
            "actions": [{ "type": "pointerMove", "x": 2, "y": 2 }] }]))
        .await;

    chord(&page, &[SHIFT], F10).await;
    page.browser
        .wait_for(
            "the focus on Cut, the menu under the caret",
            "const a = document.activeElement; \
             const menu = document.querySelector('.ambre-ctx-menu'); \
             const pipe = document.querySelector('textarea.ambre-input'); \
             if (!a || !menu || !pipe || !a.closest('.ambre-ctx-menu')) return false; \
             const m = menu.getBoundingClientRect(), p = pipe.getBoundingClientRect(); \
             return a.textContent.includes('Cut') \
               && Math.abs(m.left - p.left) < 4 && Math.abs(m.top - p.bottom) < 4;",
            STEP,
        )
        .await;
    press(&page, &[ESCAPE]).await;
    page.browser
        .wait_for(
            "the menu closed, and the focus back on the input pipe",
            CLOSED,
            STEP,
        )
        .await;

    // Cut takes a selection. A selection draws no caret, so the menu
    // opens at the centre of the canvas (`PROSE-UI-238`).
    chord(&page, &[SHIFT], LEFT).await;
    wait_pressed(&page, "Bold", "false").await;
    chord(&page, &[SHIFT], F10).await;
    page.browser
        .wait_for("the focus on Cut over the selection", ON_CUT, STEP)
        .await;
    press(&page, &[ENTER]).await;
    page.browser
        .wait_for(
            "the menu closed after Cut, and the focus back on the input pipe",
            CLOSED,
            STEP,
        )
        .await;
    wait_counted(&page, "5 characters").await;

    // Over the whole text, the arrows reach Bold past Cut, Copy and Paste
    // (`CHROME-214`).
    chord(&page, &[CONTROL], "a").await;
    chord(&page, &[SHIFT], F10).await;
    for _ in 0..3 {
        press(&page, &[DOWN]).await;
    }
    page.browser
        .wait_for(
            "the focus on Bold",
            "const a = document.activeElement; \
             return !!a && !!a.closest('.ambre-ctx-menu') && a.textContent.includes('Bold');",
            STEP,
        )
        .await;
    press(&page, &[ENTER]).await;
    page.browser
        .wait_for(
            "the menu closed after Bold, and the focus back on the input pipe",
            CLOSED,
            STEP,
        )
        .await;
    wait_pressed(&page, "Bold", "true").await;
    let text = export_markdown(&page).await;
    assert_eq!(text.trim(), "**Hello**", "{text}");
}

/// Signs a second user in, in a second browser, and shares the document of
/// `first` with them. That browser has a profile of its own, so it holds
/// nothing of the document.
async fn invite_second(first: &Page) -> Page {
    let name = format!("belt-{}", uuid::Uuid::new_v4());
    let second = Page::home(first.relay()).await;
    second.sign_in(&name).await;
    first.share_with(&name).await;
    second
}

/// Opens the document of `first` on `second`, from the invite link `first`
/// copied.
pub(crate) async fn open_document_of(second: &Page, first: &Page) {
    let path = first.invite_link().await;
    second
        .browser
        .goto(&format!("{}{path}", second.origin))
        .await;
    second.wait_canvas().await;
}

/// `SYNC-246`: an invite sent from a document created moments before,
/// with no edit, lands. The relay holds no such document until the invite
/// creates it, so the member list shows the invitee only once it does.
/// The invitee then opens the empty document from the link.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn an_invite_on_a_fresh_document_lands() {
    let alice = Page::new_document("prose").await;
    let bob = invite_second(&alice).await;
    open_document_of(&bob, &alice).await;
    wait_counted(&bob, "0 characters").await;
}

/// `SYNC-245`: the share dialog shows the link of the invite that landed,
/// and its button puts the link on the clipboard on a click. Firefox
/// refuses a write outside the click, which is why the button exists.
/// The link copied opens the document for the invitee. A second invitation
/// of the same person asks for no confirmation (`CHROME-694`).
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn the_share_dialog_copies_the_invite_link_on_a_click() {
    let alice = Page::new_document("prose").await;
    let name = format!("belt-{}", uuid::Uuid::new_v4());
    let bob = Page::home(alice.relay()).await;
    bob.sign_in(&name).await;
    alice.share_with(&name).await;
    let copied = alice.copy_invite_link().await;
    let path = alice.invite_link().await;
    assert!(
        copied.ends_with(&path),
        "the clipboard holds {copied:?}, not {path:?}"
    );
    assert!(path.contains("#inviter="), "{path}");
    // Each page has a host of its own, so Bob opens the path the link
    // names on his host.
    open_document_of(&bob, &alice).await;

    // Alice invites Bob to a second document. She confirmed his key, so the
    // invitation goes out and no prompt holds it.
    alice.open_new("prose").await;
    alice
        .press_on(".ambre-header-end .ambre-primary-button")
        .await;
    alice.press_on(".ambre-share-input").await;
    alice.type_keys(&name).await;
    alice
        .browser
        .perform(json!([crate::page::key("\u{E007}")]))
        .await;
    alice
        .browser
        .wait_for(
            "the invitee among the members, with no confirmation",
            &format!(
                "return [...document.querySelectorAll('.ambre-share-member-name')] \
                   .some(e => e.textContent.includes({}));",
                json!(name)
            ),
            STEP,
        )
        .await;
}

/// `PROSE-131`: a paragraph one user types reaches a second user who holds
/// the document open, in a second browser.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_paragraph_one_peer_types_reaches_the_other() {
    let alice = Page::new_document("prose").await;
    write(&alice, "Hello").await;
    wait_counted(&alice, "5 characters").await;
    let bob = invite_second(&alice).await;
    open_document_of(&bob, &alice).await;
    wait_counted(&bob, "5 characters").await;

    // Bob holds the document open while Alice types on.
    type_text(&alice, " Bob").await;
    wait_counted(&alice, "9 characters").await;
    wait_counted(&bob, "9 characters").await;
    let text = wait_markdown(&bob, &["Hello Bob"]).await;
    assert_eq!(text.trim(), "Hello Bob", "{text}");
}

/// `SYNC-238`: an invitee opens the document from its link, then reloads
/// the page. The invitee opens it again from the document list, with no
/// link, and the open passes on the pin the first open kept (`SYNC-092`).
/// So does the same user in a second browser, which reads the pin with the
/// settings of the account (`SYNC-433`).
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn an_invitee_reopens_from_the_list_on_the_pin_its_link_proved() {
    let alice = Page::new_document("prose").await;
    write(&alice, "Hello").await;
    wait_counted(&alice, "5 characters").await;
    let name = format!("belt-{}", uuid::Uuid::new_v4());
    let bob = Page::home(alice.relay()).await;
    bob.sign_in(&name).await;
    alice.share_with(&name).await;
    open_document_of(&bob, &alice).await;
    wait_counted(&bob, "5 characters").await;
    let path = alice.invite_link().await;
    let path = path.split('#').next().expect("a path").to_owned();

    // The reload starts a new Sync worker, which holds no pin of its own.
    bob.browser.goto(&format!("{}/", bob.origin)).await;
    bob.press_on(".ambre-home-list .ambre-home-name").await;
    bob.wait_canvas().await;
    wait_counted(&bob, "5 characters").await;
    let route = bob
        .browser
        .script("return location.pathname + location.hash;", json!([]))
        .await;
    assert_eq!(route, Value::String(path.clone()), "the open named a link");

    let elsewhere = Page::home(alice.relay()).await;
    elsewhere.sign_in(&name).await;
    elsewhere
        .browser
        .goto(&format!("{}{path}", elsewhere.origin))
        .await;
    // The settings of the account carry the pin to every browser of its user (`SYNC-433`).
    elsewhere
        .browser
        .wait_for(
            "the document in the second browser",
            "return [...document.querySelectorAll('.ambre-statusbar .stat')] \
               .some(s => s.textContent === '5 characters');",
            crate::page::BOOT,
        )
        .await;
}

/// `PROSE-132`: two users type at once, each in a paragraph of their own.
/// The second one's Sync worker is paused while both type, so the two
/// edits cross. Both documents end on one text that keeps both edits.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
#[cfg_attr(
    feature = "firefox",
    ignore = "pauses a worker through the DevTools Protocol, which Firefox does not speak"
)]
async fn two_peers_typing_in_two_paragraphs_converge() {
    let alice = Page::new_document("prose").await;
    write(&alice, "Alpha").await;
    press(&alice, &[ENTER]).await;
    type_text(&alice, "Beta").await;
    wait_counted(&alice, "10 characters").await;
    let bob = invite_second(&alice).await;
    open_document_of(&bob, &alice).await;
    wait_counted(&bob, "10 characters").await;
    let sync = bob.worker("ambre-sync").await;
    let paused = bob.pause_worker(&sync).await;

    click_page(&bob).await;
    chord(&bob, &[CONTROL], END).await;
    type_text(&bob, " B2").await;
    chord(&alice, &[CONTROL], HOME).await;
    type_text(&alice, "A1 ").await;
    wait_counted(&alice, "13 characters").await;
    wait_counted(&bob, "13 characters").await;

    bob.resume_worker(paused).await;
    wait_counted(&alice, "16 characters").await;
    wait_counted(&bob, "16 characters").await;
    let theirs = wait_markdown(&bob, &["A1 Alpha", "Beta B2"]).await;
    let ours = wait_markdown(&alice, &["A1 Alpha", "Beta B2"]).await;
    assert_eq!(ours.trim(), "A1 Alpha\n\nBeta B2", "{ours}");
    assert_eq!(theirs, ours);
}

/// The messages the review shows, in page order.
async fn panel_replies(page: &Page) -> Vec<String> {
    page.browser
        .script(
            "return [...document.querySelectorAll('.ambre-review-thread .ambre-review-text')] \
               .map(e => e.textContent);",
            json!([]),
        )
        .await
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect()
}

/// Waits until the review shows `reply` among its messages.
async fn wait_reply(page: &Page, reply: &str) {
    let reply = Value::String(reply.to_owned());
    page.browser
        .wait_for(
            &format!("the reply {reply} in the panel"),
            &format!(
                "return [...document.querySelectorAll('.ambre-review-thread .ambre-review-text')] \
                   .some(e => e.textContent === {reply});"
            ),
            STEP,
        )
        .await;
}

/// Opens, from the home screen of `page`, the Prose fixture whose one
/// thread asks "Is this net or gross?" and holds one answer.
async fn open_fixture_with_a_thread(page: &Page) {
    let file = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/current/prose/styled_document.ambre"),
    )
    .expect("the Prose fixture");
    page.arm_picker().await;
    page.browser
        .script(
            "document.querySelector('.ambre-home-create-file, .ambre-home-alt-file').click();",
            json!([]),
        )
        .await;
    page.pick("styled_document.ambre", "application/octet-stream", &file)
        .await;
    page.browser
        .wait_for(
            "a Prose route",
            "return location.pathname.startsWith('/prose/');",
            STEP,
        )
        .await;
    page.wait_canvas().await;
}

/// `PROSE-FEAT-190`: a reply posted from the review lands last in its
/// thread, as the review then shows it. The thread comes from a file. A file opens as a document of its own, never shared
/// (`ambre-spec-docfile.md`), so no second browser reads the reply.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_reply_posted_from_the_panel_lands_last_in_its_thread() {
    let page = Page::home(Arc::new(Relay::start().await)).await;
    page.sign_in(&format!("belt-{}", uuid::Uuid::new_v4()))
        .await;
    open_fixture_with_a_thread(&page).await;
    page.browser
        .wait_for(
            "the count of the open thread",
            "return document.querySelector('.ambre-ctx-head .ambre-review-count')?.textContent === '1';",
            STEP,
        )
        .await;
    page.browser
        .script(
            "document.querySelector('.ambre-ctx-head .ambre-review-button').click();",
            json!([]),
        )
        .await;
    wait_reply(&page, "Net.").await;

    page.browser
        .script(
            "const i = document.querySelector('.ambre-review-thread input'); \
             i.focus(); i.value = 'Gross, in fact.'; \
             i.dispatchEvent(new Event('input', { bubbles: true }));",
            json!([]),
        )
        .await;
    page.browser
        .script(
            "[...document.querySelectorAll('.ambre-review-thread .ambre-action')] \
               .find(b => b.textContent === 'Send').click();",
            json!([]),
        )
        .await;
    wait_reply(&page, "Gross, in fact.").await;
    assert_eq!(
        panel_replies(&page).await,
        ["Is this net or gross?", "Net.", "Gross, in fact."]
    );
}

/// `SRV-310`, `SRV-309`: the stack that `deploy/compose/compose.yml` starts on one host, or
/// that the chart of `deploy/chart/` deploys on a cluster, serves the suite. The page is
/// cross-origin isolated, and two members sign in. The second joins the document of the first
/// from the invite link, and both read one text. The stack runs apart, behind its TLS front,
/// at `SELFHOST_ORIGIN` (`just selfhost-test`, `just chart-test`).
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the self-hosted stack of deploy/compose; run just selfhost-test"]
async fn the_self_hosted_stack_serves_two_members_one_document() {
    let origin =
        std::env::var("SELFHOST_ORIGIN").unwrap_or_else(|_| "https://localhost".to_owned());
    let alice = Page::at(&origin).await;
    let isolated = alice
        .browser
        .script("return self.crossOriginIsolated === true;", json!([]))
        .await;
    assert_eq!(
        isolated,
        json!(true),
        "the page is not cross-origin isolated"
    );
    alice
        .sign_in(&format!("belt-{}", uuid::Uuid::new_v4()))
        .await;
    alice.open_new("prose").await;
    write(&alice, "Hosted").await;
    wait_counted(&alice, "6 characters").await;

    let bob_name = format!("belt-{}", uuid::Uuid::new_v4());
    let bob = Page::at(&origin).await;
    bob.sign_in(&bob_name).await;
    alice.share_with(&bob_name).await;
    open_document_of(&bob, &alice).await;
    wait_counted(&bob, "6 characters").await;

    click_page(&bob).await;
    press(&bob, &[END]).await;
    type_text(&bob, " here").await;
    wait_counted(&alice, "11 characters").await;
    let ours = wait_markdown(&alice, &["Hosted here"]).await;
    assert_eq!(ours.trim(), "Hosted here", "{ours}");
}

/// Picks `item` from the slash menu at the caret. Its name is typed with the
/// slash, in one run of keys.
async fn pick_from_menu(page: &Page, item: &str) {
    type_text(page, &format!("/{item}")).await;
    page.browser
        .wait_for(
            "the slash menu",
            "return !!document.querySelector('.ambre-prose-slash-menu');",
            STEP,
        )
        .await;
    press(page, &[ENTER]).await;
}

/// `PROSE-UI-491`: with the caret in a table cell, Backspace takes the letter
/// before it and Delete the one after it.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn backspace_and_delete_take_a_letter_in_a_table_cell() {
    let page = Page::new_document("prose").await;
    click_page(&page).await;
    pick_from_menu(&page, "Table").await;
    page.browser
        .wait_for(
            "the size picker",
            "const b = document.querySelector('.ambre-prose-picker-insert'); \
             if (!b) return false; b.click(); return true;",
            STEP,
        )
        .await;
    // The caret enters the first cell once the Logic thread made the table.
    page.wait_announced("Table cell, empty").await;
    type_text(&page, "abcd").await;
    wait_counted(&page, "4 characters").await;
    press(&page, &[LEFT, LEFT, BACKSPACE]).await;
    wait_counted(&page, "3 characters").await;
    press(&page, &[DELETE]).await;
    wait_counted(&page, "2 characters").await;
    let text = export_markdown(&page).await;
    assert!(text.contains("| ad"), "{text}");
}

/// `PROSE-UI-499`, `PROSE-UI-500`, `PROSE-UI-501`: keys that wait for nothing
/// on the page. A heading then a table, each picked right after an Enter.
/// Enter takes the size the picker shows, and the letters typed at once land
/// in the first cell.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn commands_typed_without_a_pause_all_land() {
    let page = Page::new_document("prose").await;
    click_page(&page).await;
    // One batch of keys, so the driver leaves no pause between two of them.
    let runs = [
        ("above", 1),
        ("/Heading 1", 1),
        ("Title", 1),
        ("/Table", 2),
        ("abcd", 0),
    ];
    let keys: Vec<String> = runs
        .iter()
        .flat_map(|(text, enters)| {
            text.chars()
                .map(String::from)
                .chain(std::iter::repeat_n(ENTER.to_owned(), *enters))
        })
        .collect();
    press(&page, &keys.iter().map(String::as_str).collect::<Vec<_>>()).await;
    let text = wait_markdown(&page, &["above\n", "# Title\n", "| abcd"]).await;
    assert!(!text.contains('/'), "a command stayed as text: {text}");
    page.browser
        .wait_for(
            "the picker closed",
            "return !document.querySelector('.ambre-prose-table-picker');",
            STEP,
        )
        .await;
}

/// How many glyphs the line under the heading of the page draws: the runs of
/// columns that hold dark ink. The dots that lead to the page number are too
/// low to count as one.
async fn glyphs_under_the_heading(page: &Page) -> usize {
    let shot = page.canvas_shot().await;
    let ink = |x: u32| {
        (155..215)
            .filter(|y| {
                let pixel = shot.get_pixel(x, *y);
                pixel.0.iter().all(|channel| *channel < 0x80)
            })
            .count()
    };
    let columns: Vec<usize> = (150..shot.width() - 30).map(ink).collect();
    columns
        .split(|height| *height == 0)
        .filter(|run| run.iter().any(|height| *height > 2))
        .count()
}

/// Waits until the line under the heading draws `count` glyphs.
async fn wait_glyphs(page: &Page, count: usize) {
    let deadline = std::time::Instant::now() + STEP;
    loop {
        let drawn = glyphs_under_the_heading(page).await;
        if drawn == count {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the line draws {drawn} glyphs, not {count}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
}

/// `PROSE-FEAT-447`: the table of contents takes a heading typed after it,
/// and a document opened again prints its page numbers. The entry of the
/// heading "One" draws three letters, then its number.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_reopened_table_of_contents_prints_its_page_numbers() {
    let page = Page::new_document("prose").await;
    // The table lands under the paragraph, which keeps the caret and then
    // becomes the heading.
    click_page(&page).await;
    pick_from_menu(&page, "Table of contents").await;
    pick_from_menu(&page, "Heading 1").await;
    type_text(&page, "One").await;
    wait_glyphs(&page, 4).await;
    page.reopen().await;
    wait_glyphs(&page, 4).await;
}

/// `PROSE-UI-552`, `PROSE-UI-557`: the toggle of the status bar opens the
/// headings the page holds. A press on one puts the caret at its start, and
/// the next key types there.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_heading_pressed_in_the_list_takes_the_next_key() {
    let page = Page::new_document("prose").await;
    click_page(&page).await;
    pick_from_menu(&page, "Heading 1").await;
    type_text(&page, "One").await;
    press(&page, &[ENTER]).await;
    pick_from_menu(&page, "Heading 2").await;
    type_text(&page, "Two").await;
    page.press_on(".statusbar-toggle[aria-label='Headings']")
        .await;
    let step = "const left = [...document.querySelectorAll('nav li span')]\
                .map(el => el.getBoundingClientRect().left); return left[1] - left[0] === 14;";
    page.browser
        .wait_for("one step in under One", step, STEP)
        .await;
    page.press_on("nav button[aria-label='Two, level 2']").await;
    let focus = "return document.activeElement.matches('.ambre-input');";
    page.browser.wait_for("the page focus", focus, STEP).await;
    type_text(&page, "x").await;
    wait_markdown(&page, &["# One", "## xTwo"]).await;
}

/// The box of the magenta picture on the canvas: its left, top, right and
/// bottom edges. `None` while the page draws none.
async fn picture_drawn(page: &Page) -> Option<[u32; 4]> {
    let shot = page.canvas_shot().await;
    shot.enumerate_pixels()
        .filter(|(_, _, pixel)| pixel.0[0] > 0xE0 && pixel.0[1] < 0x20 && pixel.0[2] > 0xE0)
        .fold(None, |held, (x, y, _)| {
            let [x0, y0, x1, y1] = held.unwrap_or([x, y, x, y]);
            Some([x0.min(x), y0.min(y), x1.max(x), y1.max(y)])
        })
}

/// Waits until the picture stands at `wanted`, or until it is gone. The
/// outline of a selected picture may cover its last pixels.
async fn wait_picture(page: &Page, wanted: Option<[u32; 4]>) {
    let deadline = std::time::Instant::now() + STEP;
    loop {
        let drawn = picture_drawn(page).await;
        let same = match (drawn, wanted) {
            (Some(drawn), Some(wanted)) => {
                drawn.iter().zip(wanted).all(|(a, b)| a.abs_diff(b) <= 2)
            }
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the picture stands at {drawn:?}, not {wanted:?}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
}

/// Inserts a square picture from a file, and waits until the page draws it.
async fn insert_square(page: &Page) -> [u32; 4] {
    page.arm_picker().await;
    page.command("Insert a picture").await;
    page.pick("one.png", "image/png", &square_file()).await;
    square_drawn(page).await
}

/// The PNG file of a square picture.
fn square_file() -> Vec<u8> {
    let square = image::RgbImage::from_pixel(120, 120, image::Rgb([255, 0, 255]));
    let mut png = std::io::Cursor::new(Vec::new());
    square
        .write_to(&mut png, image::ImageFormat::Png)
        .expect("a PNG");
    png.into_inner()
}

/// Waits until the page draws the square picture.
async fn square_drawn(page: &Page) -> [u32; 4] {
    let deadline = std::time::Instant::now() + STEP;
    loop {
        if let Some(at) = picture_drawn(page).await {
            break at;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "no picture reached the page"
        );
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
}

/// Some steps of the mouse, which stays down between two calls.
async fn mouse(page: &Page, actions: Value) {
    page.browser
        .perform(json!([{
            "type": "pointer", "id": "mouse",
            "parameters": { "pointerType": "mouse" }, "actions": actions,
        }]))
        .await;
}

/// `PROSE-UI-510`, `PROSE-UI-505`, `PROSE-UI-506`: the keyboard reaches a
/// selected picture. Escape gives it its size back while the button still
/// holds a handle, and the release changes nothing. Delete removes it, and
/// one undo draws it again where it stood. A cut and a paste do too
/// (`PROSE-UI-518`).
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_selected_picture_answers_escape_and_delete() {
    let page = Page::new_document("prose").await;
    write(&page, "above").await;
    wait_counted(&page, "5 characters").await;
    let at = insert_square(&page).await;

    let (ox, oy) = page.canvas_origin().await;
    let [x0, y0, x1, y1] = at.map(f64::from);
    let middle = (ox + (x0 + x1) / 2.0, oy + (y0 + y1) / 2.0);
    page.browser.perform(json!([drag(middle, middle, 0)])).await;
    let corner = ((ox + x1) as i64, (oy + y1) as i64);
    mouse(
        &page,
        json!([
            { "type": "pointerMove", "x": corner.0, "y": corner.1 },
            { "type": "pointerDown", "button": 0 },
            { "type": "pointerMove", "duration": 16, "x": corner.0 + 60, "y": corner.1 + 60 },
        ]),
    )
    .await;
    press(&page, &[ESCAPE]).await;
    mouse(
        &page,
        json!([
            { "type": "pointerMove", "duration": 16, "x": corner.0 + 80, "y": corner.1 + 80 },
            { "type": "pointerUp", "button": 0 },
        ]),
    )
    .await;
    // Each command lands in order, so the undo of the removal proves that the
    // drag wrote no size before it.
    press(&page, &[DELETE]).await;
    wait_picture(&page, None).await;
    wait_counted(&page, "5 characters").await;
    chord(&page, &[CONTROL], "z").await;
    wait_picture(&page, Some(at)).await;

    // The undo selected nothing, so a press selects the picture again.
    page.browser.perform(json!([drag(middle, middle, 0)])).await;
    chord(&page, &[CONTROL], "x").await;
    wait_picture(&page, None).await;
    wait_counted(&page, "5 characters").await;
    chord(&page, &[CONTROL], "v").await;
    wait_picture(&page, Some(at)).await;
}

/// `PROSE-UI-521`, `PROSE-UI-522`: a copied picture pastes into another
/// document of the same page. It then pastes into one that a new load of the
/// page opens, which keeps nothing but the clipboard, as another tab does.
/// Firefox takes no private type, so its other tab reads the text alone.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_copied_picture_pastes_into_another_document() {
    let page = Page::new_document("prose").await;
    page.browser.permit("clipboard-read").await;
    write(&page, "above").await;
    wait_counted(&page, "5 characters").await;
    let [x0, y0, x1, y1] = insert_square(&page).await.map(f64::from);
    page.browser.script(RECORD_CLIPBOARD, json!([])).await;
    let (ox, oy) = page.canvas_origin().await;
    let middle = (ox + (x0 + x1) / 2.0, oy + (y0 + y1) / 2.0);
    page.browser.perform(json!([drag(middle, middle, 0)])).await;
    chord(&page, &[CONTROL], "c").await;
    // The copy is written once with its address. Chrome writes it again with
    // its file, and Firefox keeps the file in the page alone (`UI-THREAD-089`).
    let writes = if cfg!(feature = "firefox") { 1 } else { 2 };
    page.browser
        .wait_for(
            "the writes of the copy",
            &format!(
                "return beltClip.writes.filter(w => w.ended === 'landed').length >= {writes};"
            ),
            STEP,
        )
        .await;

    page.browser
        .script(
            "history.pushState(null, '', arguments[0]); \
             window.dispatchEvent(new PopStateEvent('popstate'));",
            json!([format!("/prose/{}", uuid::Uuid::now_v7())]),
        )
        .await;
    wait_picture(&page, None).await;
    paste_square(&page).await;
    if cfg!(feature = "firefox") {
        return;
    }
    page.open_new("prose").await;
    paste_square(&page).await;
}

/// Types in the document on the page, then pastes the square there. Nothing on
/// a Firefox page tells when the file of the copy came. A paste before it is
/// refused and writes nothing, so Firefox pastes again until one lands.
async fn paste_square(page: &Page) {
    page.wait_canvas().await;
    write(page, "other").await;
    wait_counted(page, "5 characters").await;
    chord(page, &[CONTROL], "v").await;
    let deadline = std::time::Instant::now() + STEP;
    let mut looks = 0;
    while picture_drawn(page).await.is_none() {
        assert!(
            std::time::Instant::now() < deadline,
            "no picture was pasted"
        );
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        looks += 1;
        if cfg!(feature = "firefox") && looks % 10 == 0 {
            chord(page, &[CONTROL], "v").await;
        }
    }
}

/// `PROSE-UI-527`, `PROSE-UI-530`: a cut of a whole text takes the picture in
/// it, and one undo gives both back. The passage then pastes into another
/// document with its text and its picture.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_cut_passage_pastes_its_picture_into_another_document() {
    let page = Page::new_document("prose").await;
    page.browser.permit("clipboard-read").await;
    write(&page, "above").await;
    press(&page, &[ENTER]).await;
    type_text(&page, "below").await;
    press(&page, &[UP]).await;
    wait_counted(&page, "2 words").await;
    let at = insert_square(&page).await;
    // `Page::command` puts the focus on the canvas, which hears no cut.
    page.browser
        .script("document.querySelector('.ambre-input').focus();", json!([]))
        .await;
    page.browser.script(RECORD_CLIPBOARD, json!([])).await;
    chord(&page, &[CONTROL], "a").await;
    chord(&page, &[CONTROL], "x").await;
    wait_picture(&page, None).await;
    wait_counted(&page, "0 words").await;
    chord(&page, &[CONTROL], "z").await;
    wait_picture(&page, Some(at)).await;
    wait_counted(&page, "2 words").await;
    // As for a copied picture: Chrome writes the copy again with its file.
    let writes = if cfg!(feature = "firefox") { 1 } else { 2 };
    page.browser
        .wait_for(
            "the writes of the cut",
            &format!(
                "return beltClip.writes.filter(w => w.ended === 'landed').length >= {writes};"
            ),
            STEP,
        )
        .await;
    page.browser
        .script(
            "history.pushState(null, '', arguments[0]); \
             window.dispatchEvent(new PopStateEvent('popstate'));",
            json!([format!("/prose/{}", uuid::Uuid::now_v7())]),
        )
        .await;
    wait_picture(&page, None).await;
    paste_square(&page).await;
    // Firefox pastes until the file came, so its text may land twice.
    if cfg!(not(feature = "firefox")) {
        wait_counted(&page, "2 words").await;
    }
}

/// `PROSE-UI-544`: a Select all takes the picture that ends the document. A
/// deletion removes it, and one undo gives it back with the text. A cut then
/// carries it to the next paste.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_select_all_takes_the_picture_that_ends_the_document() {
    let page = Page::new_document("prose").await;
    page.browser.permit("clipboard-read").await;
    write(&page, "above").await;
    wait_counted(&page, "1 word").await;
    let at = insert_square(&page).await;
    // `Page::command` puts the focus on the canvas, which hears no cut.
    page.browser
        .script("document.querySelector('.ambre-input').focus();", json!([]))
        .await;
    chord(&page, &[CONTROL], "a").await;
    press(&page, &[DELETE]).await;
    wait_picture(&page, None).await;
    wait_counted(&page, "0 words").await;
    chord(&page, &[CONTROL], "z").await;
    wait_picture(&page, Some(at)).await;
    wait_counted(&page, "1 word").await;
    chord(&page, &[CONTROL], "a").await;
    chord(&page, &[CONTROL], "x").await;
    wait_picture(&page, None).await;
    paste_square(&page).await;
}

/// `PROSE-UI-226`, `UI-THREAD-090`: a screenshot pasted from the clipboard
/// reaches the page, and so does the picture a pasted page holds, with its
/// text. One undo takes each paste back.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_pasted_page_and_a_screenshot_land_their_pictures() {
    use base64::Engine as _;
    let page = Page::new_document("prose").await;
    write(&page, "above").await;
    wait_counted(&page, "1 word").await;
    let square = image::RgbImage::from_pixel(120, 120, image::Rgb([255, 0, 255]));
    let mut png = std::io::Cursor::new(Vec::new());
    square
        .write_to(&mut png, image::ImageFormat::Png)
        .expect("a PNG");
    let png = base64::engine::general_purpose::STANDARD.encode(png.into_inner());
    let html = format!("<p>one</p><p><img src='data:image/png;base64,{png}'></p><p>two</p>");
    for (html, text, counted) in [("", "", "1 word"), (html.as_str(), "one two", "2 words")] {
        page.browser
            .script(
                // Firefox takes no transfer in the constructor of the event.
                "const [png, html, text] = arguments; \
                 const data = new DataTransfer(); \
                 if (html) { data.setData('text/html', html); data.setData('text/plain', text); } \
                 else data.items.add(new File([Uint8Array.from(atob(png), c => c.charCodeAt(0))], \
                   'image.png', { type: 'image/png' })); \
                 const paste = new ClipboardEvent('paste', { bubbles: true, cancelable: true }); \
                 Object.defineProperty(paste, 'clipboardData', { value: data }); \
                 document.activeElement.dispatchEvent(paste);",
                json!([png, html, text]),
            )
            .await;
        let deadline = std::time::Instant::now() + STEP;
        while picture_drawn(&page).await.is_none() {
            assert!(
                std::time::Instant::now() < deadline,
                "no picture was pasted beside the text {text:?}"
            );
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        }
        wait_counted(&page, counted).await;
        chord(&page, &[CONTROL], "z").await;
        wait_picture(&page, None).await;
        wait_counted(&page, "1 word").await;
    }
}

/// The colours a peer's caret is drawn in (`PRESENCE-006`): the nine avatar
/// colours of `ambre_draw::peer::IDENTITY_COLOURS`, which this crate does not
/// link.
const PEER_COLOURS: [[u8; 3]; 9] = [
    [0xc9, 0xa2, 0x27],
    [0x2f, 0x6f, 0xd6],
    [0x2f, 0x8f, 0x5b],
    [0x8a, 0x4f, 0xd1],
    [0x13, 0x8a, 0x86],
    [0xc2, 0x3a, 0x78],
    [0x3f, 0x8a, 0x2f],
    [0x8f, 0x6a, 0x00],
    [0x5b, 0x64, 0x72],
];

/// The top left corner of the tab over a peer's caret, in canvas pixels.
/// Nothing else on the page is a block of three pixels of a peer's colour.
/// `None` while the page draws no peer.
async fn peer_caret(page: &Page) -> Option<(u32, u32)> {
    let shot = page.canvas_shot().await;
    let (width, height) = shot.dimensions();
    (0..height.saturating_sub(2))
        .flat_map(|y| (0..width.saturating_sub(2)).map(move |x| (x, y)))
        .find(|(x, y)| {
            let first = shot.get_pixel(*x, *y).0;
            PEER_COLOURS.contains(&first)
                && (0..3).all(|dy| (0..3).all(|dx| shot.get_pixel(x + dx, y + dy).0 == first))
        })
}

/// Waits until the page draws a peer's caret at a place `wanted` accepts.
async fn wait_peer_caret(
    page: &Page,
    what: &str,
    wanted: impl Fn((u32, u32)) -> bool,
) -> (u32, u32) {
    let deadline = std::time::Instant::now() + STEP;
    loop {
        let drawn = peer_caret(page).await;
        if let Some(at) = drawn.filter(|at| wanted(*at)) {
            return at;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "{what}: the peer's caret is drawn at {drawn:?}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
}

/// How many lines of text the page draws between two heights of the canvas:
/// the runs of rows that hold dark ink.
async fn lines_between(page: &Page, top: u32, bottom: u32) -> usize {
    let shot = page.canvas_shot().await;
    let inked = |y: u32| {
        (150..600).any(|x| {
            let pixel = shot.get_pixel(x, y);
            pixel.0.iter().all(|channel| *channel < 0x80)
        })
    };
    (top..bottom).filter(|y| inked(*y) && !inked(y - 1)).count()
}

/// `PROSE-FEAT-485`: a picture chosen from a file lands after the paragraph
/// the caret stands in, here the second of three.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_picture_lands_after_the_paragraph_of_the_caret() {
    let page = Page::new_document("prose").await;
    // No letter here has a dot or a gap, so each line is one run of ink.
    write(&page, "one").await;
    press(&page, &[ENTER]).await;
    type_text(&page, "two").await;
    press(&page, &[ENTER]).await;
    type_text(&page, "three").await;
    press(&page, &[UP]).await;
    let [_, top, _, bottom] = insert_square(&page).await;
    let above = lines_between(&page, 60, top - 6).await;
    let below = lines_between(&page, bottom + 6, bottom + 100).await;
    assert_eq!((above, below), (2, 1), "the picture at {top} to {bottom}");
}

/// `PROSE-UI-601`, `PROSE-IO-193`: a picture dropped under the first of three
/// lines lands there, the caret being in the last one. A document dropped on
/// the page is imported.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_picture_dropped_between_two_paragraphs_lands_there() {
    let page = Page::new_document("prose").await;
    // No letter here has a dot or a gap, so each line is one run of ink.
    write(&page, "one").await;
    let (x, y) = first_mark(&page).await;
    let under = (f64::from(x) + 100.0, f64::from(y) + 10.0);
    for text in ["two", "three"] {
        press(&page, &[ENTER]).await;
        type_text(&page, text).await;
    }
    page.drop_file(under, "one.png", "image/png", &square_file())
        .await;
    let [_, top, _, bottom] = square_drawn(&page).await;
    let above = lines_between(&page, 60, top - 6).await;
    let below = lines_between(&page, bottom + 6, bottom + 100).await;
    assert_eq!((above, below), (1, 2), "the picture at {top} to {bottom}");

    page.drop_file(under, "notes.md", "", b"four and five")
        .await;
    wait_counted(&page, "27 characters").await;
}

/// `PROSE-174`: a peer sees the caret of a user move, by a key and as they
/// type.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_peer_sees_the_caret_of_a_user_move() {
    let alice = Page::new_document("prose").await;
    write(&alice, "Hello").await;
    wait_counted(&alice, "5 characters").await;
    let bob = invite_second(&alice).await;
    open_document_of(&bob, &alice).await;
    wait_counted(&bob, "5 characters").await;

    click_page(&alice).await;
    // The click left the caret at the end of the line. A slow page may still
    // show it there after the key.
    let clicked = wait_peer_caret(&bob, "after the click", |_| true).await;
    press(&alice, &[HOME]).await;
    let start = wait_peer_caret(&bob, "at the start", |at| at.0 + 20 < clicked.0).await;
    press(&alice, &[END]).await;
    let end = wait_peer_caret(&bob, "after End", |at| at.0 > start.0 + 20).await;
    type_text(&alice, " and more").await;
    let typed = wait_peer_caret(&bob, "after typing", |at| at.0 > end.0 + 20).await;
    press(&alice, &[ENTER]).await;
    wait_peer_caret(&bob, "after Enter", |at| {
        at.1 > typed.1 && at.0.abs_diff(start.0) <= 2
    })
    .await;
}

/// The middle of the leftmost mark the top of the page draws, on the canvas.
async fn first_mark(page: &Page) -> (u32, u32) {
    let shot = page.canvas_shot().await;
    let inked = |x: u32, y: u32| shot.get_pixel(x, y).0.iter().all(|channel| *channel < 0x80);
    let column = |x: u32| (90..200).filter(|y| inked(x, *y)).collect::<Vec<_>>();
    let x0 = (90..600)
        .find(|x| !column(*x).is_empty())
        .expect("the page draws a mark");
    let rows = column(x0);
    (x0, (rows[0] + rows[rows.len() - 1]) / 2)
}

/// `PROSE-UI-570`: a press on the box of a checklist item ticks it, a second
/// press clears it, and one undo takes a press back. The next letter lands
/// where the caret was.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn a_press_on_a_checklist_box_ticks_and_clears_it() {
    let page = Page::new_document("prose").await;
    click_page(&page).await;
    pick_from_menu(&page, "Task list").await;
    wait_markdown(&page, &["[ ]"]).await;
    // The export took the focus. The item lands under the paragraph that
    // keeps the caret, so a click and a chord put it in the item.
    click_page(&page).await;
    chord(&page, &[CONTROL], END).await;
    type_text(&page, "milk").await;
    wait_markdown(&page, &["[ ] milk"]).await;
    let (x, y) = first_mark(&page).await;
    let (ox, oy) = page.canvas_origin().await;
    let at = (ox + f64::from(x) + 4.0, oy + f64::from(y));
    let press_box = json!([drag(at, at, 0)]);
    page.browser.perform(press_box.clone()).await;
    wait_markdown(&page, &["[x] milk"]).await;
    page.browser.perform(press_box.clone()).await;
    wait_markdown(&page, &["[ ] milk"]).await;
    page.browser.perform(press_box.clone()).await;
    chord(&page, &[CONTROL], "z").await;
    wait_markdown(&page, &["[ ] milk"]).await;
    page.browser.perform(press_box).await;
    type_text(&page, "y").await;
    wait_markdown(&page, &["[x] milky"]).await;
}

/// `PROSE-UI-567`, `PROSE-UI-568`, `PROSE-UI-572`: Tab walks the cells of a
/// table and Shift with Tab walks back, over the text it selects. Tab in the
/// last cell adds a row, and the letters typed at once land in it.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn tab_walks_the_cells_of_a_table_and_adds_a_row() {
    let page = Page::new_document("prose").await;
    click_page(&page).await;
    pick_from_menu(&page, "Table").await;
    press(&page, &[ENTER]).await;
    page.wait_announced("Table cell, empty").await;
    // The size the picker shows depends on where the pointer rests.
    let table = |text: &str| -> Vec<String> {
        let lines = text.lines().filter(|line| line.starts_with('|'));
        lines.map(str::to_owned).collect()
    };
    let empty = table(&wait_markdown(&page, &["| ---"]).await);
    let cols = empty[0].matches('|').count() - 1;
    // One line of dashes stands between the head and the rows.
    let cells = cols * (empty.len() - 1);
    // The export took the focus: the keys carry the caret back to the first
    // cell.
    click_page(&page).await;
    chord(&page, &[CONTROL], HOME).await;
    press(&page, &[DOWN]).await;
    let keys: Vec<&str> = ["x", TAB].repeat(cells);
    press(&page, &keys).await;
    type_text(&page, "y").await;
    // Back to the last cell of the old rows, whose text the letter replaces.
    chord(&page, &[SHIFT], TAB).await;
    type_text(&page, "z").await;
    let text = wait_markdown(&page, &["| z |"]).await;
    let filled = table(&text);
    assert_eq!(filled.len(), empty.len() + 1, "one more row: {text}");
    assert_eq!(text.matches('x').count(), cells - 1, "{text}");
    assert!(filled[filled.len() - 1].starts_with("| y"), "{text}");
    assert!(filled[filled.len() - 2].ends_with("| z |"), "{text}");
    assert!(!text.contains('\t'), "no tab in the text: {text}");
}
