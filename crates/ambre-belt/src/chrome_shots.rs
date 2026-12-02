//! The shared chrome screenshots beside the mockup. One user opens a Prose
//! document, a Trame sheet and a Toile board, each seeded with the content of
//! the shared chrome mockup under `research/mockups`. The shots then put each
//! state of the app beside the render of the same state in the mockup.
//!
//! The mockup draws its desktop frame at 1280 by 660 pixels and its phone
//! screen at 370 by 726 under the system bar. The app takes the same
//! viewport, so a pair compares the two at one scale: no side is resized.
//!
//! A state the app cannot reach keeps its render. The app shot beside it
//! shows the closest state the app reaches, and its file name says so.

#[cfg(test)]
pub(crate) mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use serde_json::{Value, json};

    use crate::driver::Browser;
    use crate::murmure::tests::{F10, SHIFT};
    use crate::murmure_shots::tests::{Device, app_theme, capture, emulate, write_pair};
    use crate::page::{Page, STEP, drag, key};
    use crate::relay::Relay;

    /// The desktop of the mockup: its frame is 1280 by 660 pixels at any
    /// viewport wider than 1312.
    pub(crate) const DESKTOP: Device = Device {
        name: "desktop",
        width: 1280,
        height: 660,
        mobile: false,
    };

    /// The phone of the mockup: its frame is 390 by 780, less a bezel of 10
    /// on each side and the system bar of 34.
    pub(crate) const PHONE: Device = Device {
        name: "phone",
        width: 370,
        height: 726,
        mobile: true,
    };

    /// The WebDriver codes of the keys the shots press.
    const CONTROL: &str = "\u{E009}";
    const ESCAPE: &str = "\u{E00C}";
    const HOME: &str = "\u{E011}";
    const RIGHT: &str = "\u{E014}";
    const DOWN: &str = "\u{E015}";

    /// The three applications, in the order the shots take them. The seed
    /// leaves each document untitled: the header shows no field to name it.
    const KINDS: [&str; 3] = ["prose", "trame", "toile"];

    /// The letter of the Prose canvas of the mockup.
    const LETTER: &str = "## Meeting of 12 December\n\n\
        Dear members, the autumn workshop showed that several people can write one document \
        without ever waiting for anyone. Each keeps their own copy, and convergence without a \
        server reconciles the changes as soon as the machines meet again.\n\n\
        We propose three topics for the session: next year's budget, the workshop calendar and \
        the welcome of new members.\n\n\
        The minutes will be shared in Ambre the same evening. You can comment on them right in \
        the margin, with no attachment and no message thread.\n\n\
        The committee\n";

    /// The sheet of the Trame canvas of the mockup.
    const BUDGET: &str = "Item,Q1,Q2,Q3,Q4,Total\n\
        Rent,2400,2400,2400,2400,9600\n\
        Energy,610,380,290,720,2000\n\
        Equipment,1150,300,0,900,2350\n\
        Workshops,800,1200,650,1400,4050\n\
        Communication,240,180,300,240,960\n\
        Total,5200,4460,3640,5660,18960\n";

    /// The other shapes of the Toile canvas of the mockup, at their places
    /// on the board of the mockup. An import lands the top-left corner of
    /// the drawing on its drop point, so the seed drops it on the screen
    /// point of [`BOARD_CORNER`]. The rectangle the shots select is drawn by
    /// hand, so the board selects it.
    const BOARD: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"900\" height=\"500\">\
        <ellipse cx=\"685\" cy=\"85\" rx=\"85\" ry=\"55\" fill=\"#dbe9f7\" stroke=\"#5d8fc9\" stroke-width=\"2\"/>\
        <rect x=\"560\" y=\"260\" width=\"200\" height=\"100\" rx=\"10\" fill=\"#dff0e3\" stroke=\"#4f9a62\" stroke-width=\"2\"/>\
        <rect x=\"10\" y=\"300\" width=\"170\" height=\"130\" fill=\"#fff3a8\"/>\
        <text x=\"645\" y=\"90\">First trial</text>\
        <text x=\"625\" y=\"315\">Retention</text>\
        <text x=\"20\" y=\"325\">Word of mouth</text>\
        </svg>";

    /// The top-left corner of [`BOARD`] on the board: the left of the note
    /// and the top of the ellipse.
    const BOARD_CORNER: (f64, f64) = (10.0, 30.0);

    /// Where the shots land: an ignored directory, emptied by each run.
    fn shots_dir() -> PathBuf {
        let dir = std::env::var_os("CHROME_SHOTS").map_or_else(
            || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/chrome-shots"),
            PathBuf::from,
        );
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a directory for the shots");
        dir
    }

    /// Polls `body` until it answers true, for at most `within`. Answers
    /// whether it did: a state the app cannot reach is a finding, not a failure.
    async fn until(page: &Page, body: &str, within: Duration) -> bool {
        let deadline = Instant::now() + within;
        loop {
            if page.browser.script(body, json!([])).await == json!(true) {
                return true;
            }
            if Instant::now() >= deadline {
                return false;
            }
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
    }

    /// Presses and releases each of `keys` in turn.
    async fn press(page: &Page, keys: &[&str]) {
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

    /// Presses `key` while `held` stays down.
    async fn chord(page: &Page, held: &[&str], key: &str) {
        let mut actions: Vec<Value> = held
            .iter()
            .map(|k| json!({ "type": "keyDown", "value": k }))
            .collect();
        actions.push(json!({ "type": "keyDown", "value": key }));
        actions.push(json!({ "type": "keyUp", "value": key }));
        actions.extend(
            held.iter()
                .rev()
                .map(|k| json!({ "type": "keyUp", "value": k })),
        );
        page.browser
            .perform(json!([{ "type": "key", "id": "keyboard", "actions": actions }]))
            .await;
    }

    /// Clicks the canvas at `at`, in canvas pixels.
    async fn click_canvas(page: &Page, at: (f64, f64)) {
        let (ox, oy) = page.canvas_origin().await;
        let p = (ox + at.0, oy + at.1);
        page.browser.perform(json!([drag(p, p, 0)])).await;
    }

    /// Runs the command `label` through the palette, then answers the picker
    /// it opens with one file.
    async fn import(page: &Page, label: &str, name: &str, media_type: &str, bytes: &[u8]) {
        page.arm_picker().await;
        page.command(label).await;
        page.pick(name, media_type, bytes).await;
        tokio::time::sleep(Duration::from_millis(1500)).await;
    }

    /// The text of the clipboard, or an empty string.
    async fn clipboard(page: &Page) -> String {
        page.browser
            .script_async(
                "const done = arguments[0]; \
                 navigator.clipboard.readText().then(done).catch(() => done(''));",
                json!([]),
            )
            .await
            .as_str()
            .unwrap_or_default()
            .to_owned()
    }

    /// The count of word moves from the start of the letter to the start of
    /// `the workshop calendar`, read through copies of a growing selection.
    async fn words_to_target(page: &Page) -> usize {
        page.browser.permit("clipboard-read").await;
        click_canvas(page, (300.0, 200.0)).await;
        chord(page, &[CONTROL], HOME).await;
        for k in 1..160 {
            chord(page, &[SHIFT, CONTROL], RIGHT).await;
            chord(page, &[CONTROL], "c").await;
            tokio::time::sleep(Duration::from_millis(120)).await;
            let held = clipboard(page).await;
            // A word move stops at the end of a word, so the move past
            // `budget,` reads `the`. One read can come back empty.
            if held.trim_end().ends_with("budget, the") {
                return k - 1;
            }
        }
        // The copy never read back: a selection of three words anywhere.
        30
    }

    /// The selection of each application, set or cleared.
    async fn select(page: &Page, kind: &str, selected: bool, words: usize) {
        match (kind, selected) {
            ("prose", true) => {
                click_canvas(page, (300.0, 200.0)).await;
                chord(page, &[CONTROL], HOME).await;
                for _ in 0..words {
                    chord(page, &[CONTROL], RIGHT).await;
                }
                for _ in 0..3 {
                    chord(page, &[SHIFT, CONTROL], RIGHT).await;
                }
            }
            ("prose", false) => {
                click_canvas(page, (300.0, 200.0)).await;
            }
            ("trame", _) => {
                // B2, the cell the mockup's cursor sits on.
                click_canvas(page, (170.0, 54.0)).await;
                if selected {
                    for k in [RIGHT, RIGHT, DOWN, DOWN, DOWN] {
                        chord(page, &[SHIFT], k).await;
                    }
                }
            }
            ("toile", true) => {
                // The board opens at 75 %, its origin near the corner of the
                // canvas. The point (300, 160) of the board lies inside the
                // rectangle the seed drew.
                let width = page
                    .browser
                    .script(
                        "return document.querySelector('canvas').getBoundingClientRect().width;",
                        json!([]),
                    )
                    .await
                    .as_f64()
                    .unwrap_or(0.0);
                let (ox, oy) = if width < 600.0 {
                    (-40.0, 40.0)
                } else {
                    (60.0, 50.0)
                };
                click_canvas(page, (ox + 0.75 * 300.0, oy + 0.75 * 160.0)).await;
            }
            ("toile", false) => {
                page.focus_canvas().await;
                press(page, &[ESCAPE]).await;
            }
            _ => panic!("no application {kind}"),
        }
        tokio::time::sleep(Duration::from_millis(400)).await;
    }

    /// Shows the sheet the CSV import landed on: the import adds a sheet of
    /// its own, and a reload opens the first one.
    async fn show_import(page: &Page) {
        until(
            page,
            "const t = [...document.querySelectorAll('.statusbar-tabs .tab')] \
               .find(t => t.textContent.includes('CSV')); \
             if (!t) return false; t.click(); return true;",
            STEP,
        )
        .await;
        tokio::time::sleep(Duration::from_millis(500)).await;
    }

    /// Opens a new document of `kind` and seeds it with the content of the
    /// mockup. Answers its address and the word count of the Prose target.
    async fn seed(page: &Page, kind: &str) -> (String, usize) {
        page.open_new(kind).await;
        let url = page
            .browser
            .script("return location.href;", json!([]))
            .await
            .as_str()
            .expect("the address of the document")
            .to_owned();
        let mut words = 0;
        match kind {
            "prose" => {
                import(
                    page,
                    "Import a Markdown file",
                    "letter.md",
                    "text/markdown",
                    LETTER.as_bytes(),
                )
                .await;
                words = words_to_target(page).await;
            }
            "trame" => {
                import(
                    page,
                    "Import CSV",
                    "budget.csv",
                    "text/csv",
                    BUDGET.as_bytes(),
                )
                .await;
            }
            "toile" => {
                // The board opens at 75 %, its origin at (60, 50) of the
                // canvas.
                let at = (60.0 + 0.75 * BOARD_CORNER.0, 50.0 + 0.75 * BOARD_CORNER.1);
                page.drop_file(at, "board.svg", "image/svg+xml", BOARD.as_bytes())
                    .await;
                tokio::time::sleep(Duration::from_millis(1500)).await;
                page.focus_canvas().await;
                press(page, &[ESCAPE]).await;
                // The rectangle of the mockup: (240, 120) on the board, 220 by
                // 120, drawn at 75 % from the origin at (60, 50).
                crate::toile::tests::draw_rect(page, (240.0, 140.0), (405.0, 230.0)).await;
                let (ox, oy) = page.canvas_origin().await;
                let at = json!({ "type": "pointerMove", "x": (ox + 322.0) as i64, "y": (oy + 185.0) as i64 });
                let (down, up) = (
                    json!({ "type": "pointerDown", "button": 0 }),
                    json!({ "type": "pointerUp", "button": 0 }),
                );
                page.browser
                    .perform(json!([{ "type": "pointer", "id": "mouse", "parameters": { "pointerType": "mouse" },
                        "actions": [at, down, up, down, up] }]))
                    .await;
                tokio::time::sleep(Duration::from_millis(300)).await;
                let typed: Vec<String> = "Discovery".chars().map(String::from).collect();
                press(page, &typed.iter().map(String::as_str).collect::<Vec<_>>()).await;
                press(page, &[ESCAPE]).await;
            }
            _ => panic!("no application {kind}"),
        }
        (url, words)
    }

    /// The states of the mockup the shots take on each device: the selection,
    /// then what is open over the content.
    fn states(device: &Device, kind: &str) -> Vec<(&'static str, bool)> {
        let mut out = vec![("none", false), ("selection", true)];
        if device.mobile {
            out.extend([
                ("file", false),
                ("file-export", false),
                ("account", false),
                ("doc-sheet", false),
                ("insert-sheet", false),
                ("format-sheet", true),
            ]);
            if kind != "prose" {
                out.push(("context", true));
            }
        } else {
            out.extend([
                ("panel-closed", false),
                ("file", false),
                ("file-export", false),
                ("account", false),
                ("zoom", false),
                ("palette", false),
                ("context", true),
            ]);
        }
        out
    }

    /// Opens what `state` shows over the content of the app. Answers the name
    /// of the closest state when the app has no way to reach `state`.
    async fn open_over(page: &Page, state: &str) -> Option<&'static str> {
        let click = |sel: &str| {
            format!(
                "const b = document.querySelector({}); if (!b) return false; b.click(); return true;",
                Value::String(sel.to_owned())
            )
        };
        match state {
            "none" | "selection" => None,
            "panel-closed" => {
                let ok = until(page, &click(".ambre-ctx-collapse"), STEP).await;
                (!ok).then_some("panel-open")
            }
            "file" => {
                until(page, &click(".ambre-brand .ambre-header-menu-button"), STEP).await;
                None
            }
            // Export opens its submenu beside the Ambre menu, and a sheet on
            // a phone (`CHROME-300`, `CHROME-302`).
            "file-export" => {
                until(page, &click(".ambre-brand .ambre-header-menu-button"), STEP).await;
                until(page, &click(".ambre-menu-export"), STEP).await;
                None
            }
            "account" => {
                until(
                    page,
                    &click(".ambre-account-menu .ambre-header-menu-button"),
                    STEP,
                )
                .await;
                None
            }
            "zoom" => {
                let ok = until(page, &click(".statusbar-zoom-btn"), STEP).await;
                (!ok).then_some("no-zoom-menu")
            }
            "palette" => {
                until(page, &click(".ambre-command-search"), STEP).await;
                None
            }
            "context" => {
                page.focus_canvas().await;
                chord(page, &[SHIFT], F10).await;
                let ok = until(
                    page,
                    "return !!document.querySelector('.ambre-ctx-menu');",
                    STEP,
                )
                .await;
                (!ok).then_some("no-context-menu")
            }
            // The phone sheets of the mockup have no control of their own in
            // the app: the panel sheet shows the document or the selection.
            "doc-sheet" => Some("panel-sheet"),
            "insert-sheet" => Some("creation-bar"),
            "format-sheet" => Some("panel-sheet-over-selection"),
            other => panic!("no state {other} in the mockup"),
        }
    }

    /// Closes what [`open_over`] opened, and opens the panel again.
    async fn close_over(page: &Page, state: &str) {
        if state == "panel-closed" {
            until(
                page,
                "const b = [...document.querySelectorAll('.ambre-ctx-rail button')] \
                   .find(b => /panel/i.test(b.getAttribute('aria-label') || '')); \
                 if (!b) return true; b.click(); return true;",
                STEP,
            )
            .await;
        }
        page.browser.perform(json!([key(ESCAPE)])).await;
        page.browser
            .script(
                "document.querySelectorAll('.ambre-header-menu-backdrop, .ambre-ctx-backdrop') \
                   .forEach(b => b.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true })));",
                json!([]),
            )
            .await;
        tokio::time::sleep(Duration::from_millis(300)).await;
    }

    /// Opens the mockup in a browser of its own, wide enough for its frame of
    /// 1280 pixels.
    async fn open_mockup() -> Browser {
        let downloads = std::env::temp_dir().join(format!("belt-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&downloads).expect("a download directory");
        let browser = Browser::start(&downloads).await;
        let file = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../research/mockups/shared-chrome.html")
            .canonicalize()
            .expect("the shared chrome mockup");
        browser.goto(&format!("file://{}", file.display())).await;
        browser
            .cdp(
                "Emulation.setDeviceMetricsOverride",
                json!({ "width": 1440, "height": 1200, "deviceScaleFactor": 2, "mobile": false }),
            )
            .await;
        browser
    }

    /// The script that sets the mockup in a state, as a person presses its
    /// controls. It answers the box of the frame or of the phone screen.
    const MOCKUP_STATE: &str = "const [app, dev, sel, over, theme] = arguments; \
        document.documentElement.dataset.theme = theme; \
        document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); \
        const press = (seg, v) => document.querySelector(`#${seg} button[data-v=\"${v}\"]`).click(); \
        const q = s => document.querySelector('#mock ' + s); \
        press('seg-app', app); press('seg-dev', dev); press('seg-sel', sel ? '1' : '0'); \
        if (dev === 'desktop') { \
          const closed = !!q('.panel.closed'); \
          if (closed !== (over === 'panel-closed')) q('.panel [data-act=panel]').click(); } \
        if (over === 'file') q('[data-menu=file]').click(); \
        if (over === 'file-export') press('seg-menu', 'file-export'); \
        if (over === 'account') q('[data-menu=account]').click(); \
        if (over === 'zoom') q('[data-menu=zoom]').click(); \
        if (over === 'palette') q('[data-act=palette]').click(); \
        if (over === 'context') { \
          if (dev === 'desktop') document.dispatchEvent(new KeyboardEvent('keydown', { key: 'F10', shiftKey: true, bubbles: true })); \
          else q('[data-act=sheet-ctx]').click(); } \
        if (over === 'doc-sheet') q('[data-act=sheet-doc]').click(); \
        if (over === 'insert-sheet') q('[data-act=sheet-tools]').click(); \
        if (over === 'format-sheet') q('[data-act=sheet-format]').click(); \
        const m = document.getElementById('mock'); const r = m.getBoundingClientRect(); \
        const x = r.left + scrollX, y = r.top + scrollY; \
        return dev === 'desktop' ? [x, y, r.width, r.height] : [x + 10, y + 44, r.width - 20, r.height - 54];";

    /// The render of the mockup in a state.
    async fn mockup_shot(
        browser: &Browser,
        kind: &str,
        device: &Device,
        state: &str,
        selected: bool,
        theme: &str,
    ) -> Vec<u8> {
        let rect = browser
            .script(
                MOCKUP_STATE,
                json!([kind, device.name, selected, state, theme]),
            )
            .await;
        let f = |i: usize| rect[i].as_f64().expect("a side of the frame");
        // The fonts and the transitions of the mockup settle first.
        tokio::time::sleep(Duration::from_millis(400)).await;
        capture(
            browser,
            Some(json!({ "x": f(0), "y": f(1), "width": f(2), "height": f(3), "scale": 1 })),
        )
        .await
    }

    /// The script that reads the box and the type of each element the audit
    /// measures, keyed by its selector.
    const MEASURE: &str = "const out = {}; \
        for (const sel of arguments[0]) { \
          const e = document.querySelector(sel); if (!e) { out[sel] = null; continue; } \
          const r = e.getBoundingClientRect(); const s = getComputedStyle(e); \
          out[sel] = { x: r.x, y: r.y, w: r.width, h: r.height, \
            font: s.fontSize + ' ' + s.fontWeight + ' ' + s.fontFamily, \
            color: s.color, bg: s.backgroundColor, text: (e.innerText || '').slice(0, 200) }; } \
        return out;";

    /// The elements of the app the audit measures.
    const APP_PARTS: [&str; 17] = [
        ".ambre-header",
        ".ambre-mark",
        ".ambre-header-menu-button",
        ".ambre-header .ambre-doc-name",
        ".ambre-sync",
        ".ambre-command-search",
        ".ambre-primary-button",
        ".ambre-avatar",
        ".ambre-statusbar",
        ".ambre-ctx-panel",
        ".ambre-ctx-head",
        ".ambre-ctx-section-head",
        ".ambre-creation-bar",
        ".ambre-formulabar",
        ".ambre-header-menu-list",
        ".ambre-ctx-menu",
        ".ambre-palette",
    ];

    /// The elements of the mockup the audit measures.
    const MOCK_PARTS: [&str; 17] = [
        "#mock .topbar",
        "#mock .mark",
        "#mock .logo",
        "#mock .docname",
        "#mock .sync",
        "#mock .cmdk",
        "#mock .share",
        "#mock .me .av",
        "#mock .status",
        "#mock .panel",
        "#mock .panel-head",
        "#mock .sec h4",
        "#mock .tools",
        "#mock .formula",
        "#mock .pop",
        "#mock .ctxmenu",
        "#mock .palette",
    ];

    /// The recipe chrome-shots runs this test. Each application, theme,
    /// device and state writes four files to the shots directory: the app
    /// shot, the render, the pair and the measures.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "writes the chrome screenshots for a person; run just chrome-shots"]
    async fn write_the_chrome_shots() {
        let dir = shots_dir();
        let page = Page::home(Arc::new(Relay::start().await)).await;
        page.sign_in("Alice Martin").await;
        emulate(&page.browser, &DESKTOP, "light").await;
        let mut docs = Vec::new();
        for kind in KINDS {
            docs.push((kind, seed(&page, kind).await));
        }
        let mockup = open_mockup().await;
        let mut written = Vec::new();
        for (kind, (url, words)) in docs {
            page.browser.goto(&url).await;
            page.wait_canvas().await;
            if kind == "trame" {
                show_import(&page).await;
            }
            for theme in ["light", "dark"] {
                emulate(&page.browser, &DESKTOP, theme).await;
                app_theme(&page, theme).await;
                for device in [&DESKTOP, &PHONE] {
                    emulate(&page.browser, device, theme).await;
                    // A board opens on the camera of its canvas, so each
                    // device opens the board again.
                    if kind == "toile" {
                        page.browser.goto(&url).await;
                        page.wait_canvas().await;
                    }
                    tokio::time::sleep(Duration::from_millis(1200)).await;
                    for (state, selected) in states(device, kind) {
                        select(&page, kind, selected, words).await;
                        let closest = open_over(&page, state).await;
                        tokio::time::sleep(Duration::from_millis(700)).await;
                        let app = capture(&page.browser, None).await;
                        let render =
                            mockup_shot(&mockup, kind, device, state, selected, theme).await;
                        let stem = format!("{kind}-{}-{state}-{theme}", device.name);
                        let app_name = closest.map_or_else(
                            || format!("{stem}.app.png"),
                            |near| format!("{stem}.app-closest-{near}.png"),
                        );
                        write_pair(&dir, &stem, &app_name, &app, &render);
                        let measured = json!({
                            "app": page.browser.script(MEASURE, json!([APP_PARTS])).await,
                            "mockup": mockup.script(MEASURE, json!([MOCK_PARTS])).await,
                        });
                        std::fs::write(
                            dir.join(format!("{stem}.json")),
                            serde_json::to_string_pretty(&measured).expect("the measures"),
                        )
                        .expect("the measures written");
                        written.push(app_name);
                        close_over(&page, state).await;
                    }
                }
            }
        }
        println!(
            "CHROME-SHOTS {}",
            json!({ "dir": dir.display().to_string(), "app": written })
        );
    }
}
