use super::*;

/// `CHROME-099`, `CHROME-128`, `CHROME-130`: the setup shows the 24 recovery words
/// once. The confirmation takes them off the page, and neither the page,
/// a reload nor the web storage reads them afterwards. The recovery form
/// then reads them back.
///
/// The Sync worker refuses a mistyped word, a wrong count and a bad
/// checksum, each in its own words. It reads the words the setup showed
/// as a seed. Signed out, the panel offers no recovery
/// (`CHROME-135`), so the recovery runs from the unlock face. A reload
/// before the sign-out resumes the session and shows no word either.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn the_setup_shows_the_words_once_and_the_recovery_reads_them() {
    let page = Page::home(Arc::new(Relay::start().await)).await;
    let name = unique("Ada");
    let phrase = set_up(&page, &name).await;
    let words: Vec<&str> = phrase.split(' ').collect();
    assert_eq!(words.len(), 24, "{phrase}");
    assert!(
        words
            .iter()
            .all(|word| !word.is_empty() && word.bytes().all(|b| b.is_ascii_lowercase())),
        "a word is not a lowercase list word: {phrase}"
    );

    confirm_words(&page).await;
    let gone = format!(
        "return !document.querySelector('.ambre-recovery-words') \
           && !document.body.innerHTML.includes({0}) \
           && !JSON.stringify(Object.assign({{}}, localStorage)).includes({0}) \
           && !JSON.stringify(Object.assign({{}}, sessionStorage)).includes({0});",
        Value::String(words[..3].join(" "))
    );
    page.browser
        .wait_for("the words gone from the page", &gone, STEP)
        .await;

    // A reload resumes the session the device kept (`SRV-323`), and
    // shows no word. A sign-out then shows the sign-in panel. Signed out,
    // the panel links to no recovery: the form would fail as not signed in.
    // The worker keeps the session as the words show, in a write of its
    // own. A reload before that write lands aborts it, so the reload
    // waits for the record. The record holds no word in the clear.
    let record = crate::provider::kept_record(&page, &words[..3].join(" "), true).await;
    assert_eq!(record["clear"], Value::Bool(false), "{record}");
    page.browser.goto(&format!("{}/", page.origin)).await;
    wait_list(&page, &name).await;
    assert_eq!(
        page.browser.script(&gone, json!([])).await,
        Value::Bool(true),
        "the words are readable after a reload"
    );
    sign_out_from_home(&page).await;
    page.browser
        .wait_for(
            "the sign-in panel with no recovery link",
            "return !!document.querySelector('.ambre-signin-input') \
               && !document.querySelector('.ambre-keys') \
               && !document.querySelector('.ambre-signin-recover');",
            BOOT,
        )
        .await;
    assert_eq!(
        page.browser.script(&gone, json!([])).await,
        Value::Bool(true),
        "the words are readable after the setup"
    );

    // The provider comes back to this tab, so a session holds and the
    // unlock face links to the recovery form (`CHROME-133`).
    provider_return(&page, &name).await;
    follow(&page, ".ambre-keys-recover").await;

    record_refusals(&page).await;
    let mistyped = format!("notaword {}", words[1..].join(" "));
    recover(&page, &mistyped).await;
    wait_refusal(&page, UNKNOWN_WORD).await;

    recover(&page, &words[1..].join(" ")).await;
    wait_refusal(&page, WRONG_COUNT).await;

    // The all-zero seed spells its last word `art`, never `abandon`.
    recover(&page, &["abandon"; 24].join(" ")).await;
    wait_refusal(&page, BAD_CHECKSUM).await;

    // The words the setup showed, in capitals, draw no refusal: the
    // session re-seals the seed, and the list shows with no second
    // unlock (`CHROME-133`, `SYNC-293`).
    recover(&page, &phrase.to_uppercase()).await;
    wait_list(&page, &name).await;
}

/// `CHROME-132`, `SYNC-261`: a setup ends in a session. The words cover
/// the list until the person confirms them, and the list of the new user
/// then shows, with no sign-in panel between.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn a_setup_ends_in_the_session_once_the_words_are_confirmed() {
    let page = Page::home(Arc::new(Relay::start().await)).await;
    let name = unique("Ada");
    set_up(&page, &name).await;
    // The session is announced with the words. Wait for the user's name
    // in the header, then read that the words show in a modal over the list.
    page.browser
        .wait_for(
            "the session under the words",
            &format!(
                "const user = document.querySelector('.ambre-home .ambre-avatar'); \
                 return !!user && user.title === {};",
                Value::String(name.clone())
            ),
            STEP,
        )
        .await;
    assert_eq!(
        page.browser
            .script(
                "return !!document.querySelector('.ambre-home') \
                   && !!document.querySelector('dialog[open] .ambre-recovery-words');",
                json!([]),
            )
            .await,
        Value::Bool(true),
        "the words show in no modal over the list"
    );
    confirm_words(&page).await;
    wait_list(&page, &name).await;
    assert_eq!(
        page.browser
            .script(
                "return !document.querySelector('.ambre-signin-input');",
                json!([]),
            )
            .await,
        Value::Bool(true),
        "the sign-in panel shows after the setup"
    );
    // In the session, the development panel links to the recovery
    // (`CHROME-135`).
    page.browser
        .wait_for(
            "the recovery link in the session",
            "return !!document.querySelector('.ambre-signin-recover');",
            STEP,
        )
        .await;
}

/// `CHROME-133`, `CHROME-134`, `SYNC-293`: the unlock face of a provider
/// account links to the recovery form. A recovery there re-seals the
/// account under a new passphrase and opens the list on the recovered
/// keys, with no second unlock.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn the_unlock_face_leads_to_a_recovery_that_opens_the_account() {
    let page = Page::home(Arc::new(Relay::start().await)).await;
    let name = unique("Ada");
    let phrase = set_up(&page, &name).await;
    confirm_words(&page).await;
    wait_list(&page, &name).await;

    // The provider comes back to this tab, with the state it was handed.
    provider_return(&page, &name).await;
    follow(&page, ".ambre-keys-recover").await;

    // A refusal reads on the form that covers the gate.
    record_refusals(&page).await;
    recover(&page, &["abandon"; 24].join(" ")).await;
    wait_refusal(&page, BAD_CHECKSUM).await;

    submit(
        &page,
        json!([
            [".ambre-keys-words-field", phrase],
            [".ambre-keys-passphrase", RECOVERED],
            [".ambre-keys-confirm", RECOVERED],
        ]),
    )
    .await;
    // The list shows, and no gate asks the new passphrase again (`SYNC-293`).
    wait_list(&page, &name).await;
}

/// `CHROME-553`, `CHROME-606`: the modal of the recovery words draws the
/// number of each word, from 1 to 24. In a window of 1280 x 660 px, the
/// modal shows whole and centred.
///
/// The drawn number lives in the generated content of each item. No DOM
/// read returns it, so the test reads the layout snapshot of the DevTools
/// Protocol.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
#[cfg_attr(
    feature = "firefox",
    ignore = "reads the laid-out text through the DevTools Protocol, which Firefox does not speak"
)]
async fn the_words_draw_their_numbers_in_a_modal_that_fits_the_window() {
    let page = Page::home(Arc::new(Relay::start().await)).await;
    page.browser
        .cdp(
            "Emulation.setDeviceMetricsOverride",
            json!({ "width": 1280, "height": 660, "deviceScaleFactor": 1, "mobile": false }),
        )
        .await;
    set_up(&page, &unique("Ada")).await;

    let expected: Vec<String> = (1..=24).map(|n| n.to_string()).collect();
    assert_eq!(drawn_numbers(&page).await, expected, "the drawn numbers");

    let fits = page
        .browser
        .script(
            "const box = document.querySelector('dialog[open].ambre-words-dialog') \
               .getBoundingClientRect(); \
             const [w, h] = [innerWidth, innerHeight]; \
             return { top: box.top, bottom: box.bottom, left: box.left, right: box.right, \
               whole: box.top >= 0 && box.left >= 0 && box.bottom <= h && box.right <= w, \
               centred: Math.abs(box.left + box.right - w) <= 2 \
                 && Math.abs(box.top + box.bottom - h) <= 2 };",
            json!([]),
        )
        .await;
    assert_eq!(
        fits["whole"],
        Value::Bool(true),
        "cut by the window: {fits}"
    );
    assert_eq!(fits["centred"], Value::Bool(true), "off centre: {fits}");
}

/// Reads the text laid out in the `::before` box of each item of the list of
/// the recovery words, in document order.
async fn drawn_numbers(page: &Page) -> Vec<String> {
    let snapshot = page
        .browser
        .cdp(
            "DOMSnapshot.captureSnapshot",
            json!({ "computedStyles": [] }),
        )
        .await;
    let strings = &snapshot["strings"];
    let text = |index: &Value| {
        index
            .as_u64()
            .and_then(|i| strings[usize::try_from(i).ok()?].as_str())
            .unwrap_or_default()
            .to_owned()
    };
    let document = &snapshot["documents"][0];
    let nodes = &document["nodes"];
    let parent =
        |node: u64| nodes["parentIndex"][usize::try_from(node).unwrap_or(usize::MAX)].as_u64();
    let names = nodes["nodeName"].as_array().cloned().unwrap_or_default();
    let name = |node: u64| text(&names[usize::try_from(node).unwrap_or(usize::MAX)]);
    let in_the_list = |node: u64| {
        let attributes = &nodes["attributes"][usize::try_from(node).unwrap_or(usize::MAX)];
        attributes.as_array().into_iter().flatten().any(|value| {
            text(value)
                .split(' ')
                .any(|class| class == "ambre-recovery-words")
        })
    };
    let layout = &document["layout"];
    let indices = layout["nodeIndex"].as_array().cloned().unwrap_or_default();
    let texts = layout["text"].as_array().cloned().unwrap_or_default();
    indices
        .iter()
        .zip(&texts)
        .filter_map(|(node, laid)| {
            // A box with no text of its own reads -1, a text run its string.
            laid.as_u64()?;
            let node = node.as_u64()?;
            let item = parent(node)?;
            let list = parent(item)?;
            (name(node) == "::before" && name(item) == "LI" && in_the_list(list))
                .then(|| text(laid))
        })
        .collect()
}

/// Reads the frame of the field `input` and the refusal line `line`, as
/// computed colours beside the tokens they owe. It reads the border, the
/// ring, the outline of the field inside, the ink, and the icon of the line.
const FRAME_AND_LINE: &str = "\
    const tone = (token) => { \
      const probe = document.createElement('i'); \
      probe.style.color = `var(${token})`; \
      document.body.append(probe); \
      const colour = getComputedStyle(probe).color; \
      probe.remove(); \
      return colour; \
    }; \
    const input = document.querySelector(arguments[0]); \
    const frame = input && getComputedStyle(input.closest('.ambre-inp')); \
    const inner = input && getComputedStyle(input); \
    const line = document.querySelector(arguments[1]); \
    const ink = line && getComputedStyle(line); \
    const icon = line && getComputedStyle(line, '::before'); \
    return { \
      accent: tone('--accent'), danger: tone('--error'), \
      border: frame && frame.borderTopColor, width: frame && frame.borderTopWidth, \
      ring: frame && frame.boxShadow, inner: inner && inner.borderTopWidth, \
      outline: inner && inner.outlineStyle, \
      ink: ink && ink.color, text: line && line.textContent, \
      icon: icon && icon.maskImage !== 'none' && icon.backgroundColor, \
    };";

/// `CHROME-615`, `CHROME-616`: a focused passphrase field draws an accent
/// border with its ring, and a refused field a danger border. Three refusal
/// lines read in the danger ink after an alert icon. They belong to the
/// setup face, the check of the words and the recovery form.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn a_field_keeps_its_frame_and_each_refusal_reads_in_danger_ink() {
    let page = Page::home(Arc::new(Relay::start().await)).await;
    let name = unique("Ada");
    provider_return(&page, &name).await;
    page.browser
        .wait_for(
            "the setup face",
            "const field = document.querySelector('.ambre-keys-passphrase'); \
             if (!field) return false; field.focus(); return true;",
            BOOT,
        )
        .await;
    let focused = page
        .browser
        .script(
            FRAME_AND_LINE,
            json!([".ambre-keys-passphrase", "#ambre-keys-refusal"]),
        )
        .await;
    assert_eq!(focused["border"], focused["accent"], "focused: {focused}");
    assert_eq!(focused["width"], "1px", "focused: {focused}");
    assert_eq!(focused["inner"], "0px", "focused: {focused}");
    // The frame alone draws the focus: the field inside draws no outline.
    assert_eq!(focused["outline"], "none", "focused: {focused}");
    assert!(
        focused["ring"]
            .as_str()
            .is_some_and(|ring| ring != "none" && ring.contains("3px")),
        "no ring: {focused}"
    );

    // A weak passphrase draws the refusal of the Sync worker.
    page.browser
        .script(
            "for (const field of document.querySelectorAll('.ambre-secret')) \
               field.value = 'password'; \
             document.querySelector('.ambre-signin-btn').click(); \
             document.activeElement.blur();",
            json!([]),
        )
        .await;
    page.browser
        .wait_for(
            "the refusal of a weak passphrase",
            "return !!document.querySelector('.ambre-inp.bad') \
               && document.getElementById('ambre-keys-refusal').textContent !== '';",
            STEP,
        )
        .await;
    let refused = page
        .browser
        .script(
            FRAME_AND_LINE,
            json!([".ambre-inp.bad input", "#ambre-keys-refusal"]),
        )
        .await;
    assert_eq!(refused["border"], refused["danger"], "refused: {refused}");
    assert_eq!(refused["width"], "1px", "refused: {refused}");
    assert_eq!(refused["inner"], "0px", "refused: {refused}");
    assert_eq!(refused["ink"], refused["danger"], "refused: {refused}");
    assert_eq!(refused["icon"], refused["danger"], "refused: {refused}");

    // The check of the words refuses a word typed wrong.
    set_up_keys(&page).await;
    follow(&page, ".ambre-words-continue").await;
    page.browser
        .script(
            "for (const id of ['ambre-check-first', 'ambre-check-second']) \
               document.getElementById(id).value = 'zzz'; \
             document.querySelector('.ambre-words-done').click();",
            json!([]),
        )
        .await;
    page.browser
        .wait_for(
            "the refusal of the check",
            "return document.getElementById('ambre-words-refusal').textContent !== '';",
            STEP,
        )
        .await;
    let check = page
        .browser
        .script(
            FRAME_AND_LINE,
            json!([".ambre-inp.bad input", "#ambre-words-refusal"]),
        )
        .await;
    assert_eq!(check["ink"], check["danger"], "check: {check}");
    assert_eq!(check["icon"], check["danger"], "check: {check}");

    // The recovery form, opened from the unlock face, refuses a phrase
    // that spells no seed.
    confirm_words(&page).await;
    page.browser
        .wait_for(
            "the words closed",
            "return !document.querySelector('.ambre-recovery-words');",
            STEP,
        )
        .await;
    provider_return(&page, &name).await;
    follow(&page, ".ambre-keys-recover").await;
    record_refusals(&page).await;
    recover(&page, &["abandon"; 24].join(" ")).await;
    wait_refusal(&page, BAD_CHECKSUM).await;
    let recovery = page
        .browser
        .script(
            FRAME_AND_LINE,
            json!([".ambre-keys-passphrase", ".ambre-keys-refusal"]),
        )
        .await;
    assert_eq!(recovery["ink"], recovery["danger"], "recovery: {recovery}");
    assert_eq!(recovery["icon"], recovery["danger"], "recovery: {recovery}");
}

/// `CHROME-617`: on a phone 370 px wide, the check of the recovery words
/// stacks its two fields and its two actions inside the screen. A refusal
/// shows, and nothing scrolls sideways.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
#[cfg_attr(
    feature = "firefox",
    ignore = "sets the size of the screen through the DevTools Protocol, which Firefox does not speak"
)]
async fn the_phone_check_of_the_words_stacks_inside_the_screen() {
    let page = Page::home(Arc::new(Relay::start().await)).await;
    page.browser
        .cdp(
            "Emulation.setDeviceMetricsOverride",
            json!({ "width": 370, "height": 780, "deviceScaleFactor": 1, "mobile": true }),
        )
        .await;
    set_up(&page, &unique("Ada")).await;
    follow(&page, ".ambre-words-continue").await;
    // A refusal widens nothing: the line wraps inside the screen.
    page.browser
        .script(
            "for (const id of ['ambre-check-first', 'ambre-check-second']) \
               document.getElementById(id).value = 'zzz'; \
             document.querySelector('.ambre-words-done').click();",
            json!([]),
        )
        .await;
    page.browser
        .wait_for(
            "the refusal of the check",
            "return document.getElementById('ambre-words-refusal').textContent !== '';",
            STEP,
        )
        .await;
    let laid = page
        .browser
        .script(
            "const box = (selector) => document.querySelector(selector).getBoundingClientRect(); \
             const dialog = document.querySelector('dialog[open].ambre-words-dialog'); \
             const parts = ['.ambre-words-check', '#ambre-check-first', '#ambre-check-second', \
               '.ambre-words-back', '.ambre-words-done', '#ambre-words-refusal'].map(box); \
             return { \
               inside: parts.every(part => part.left >= 0 && part.right <= innerWidth), \
               sideways: dialog.scrollWidth > dialog.clientWidth \
                 || document.documentElement.scrollWidth > innerWidth, \
               fields: box('#ambre-check-second').top >= box('#ambre-check-first').bottom, \
               actions: box('.ambre-words-done').top >= box('.ambre-words-back').bottom, \
               widths: parts.map(part => [Math.round(part.left), Math.round(part.right)]), \
               screen: innerWidth };",
            json!([]),
        )
        .await;
    assert_eq!(
        laid["inside"],
        Value::Bool(true),
        "out of the screen: {laid}"
    );
    assert_eq!(
        laid["sideways"],
        Value::Bool(false),
        "scrolls sideways: {laid}"
    );
    assert_eq!(
        laid["fields"],
        Value::Bool(true),
        "fields side by side: {laid}"
    );
    assert_eq!(
        laid["actions"],
        Value::Bool(true),
        "actions side by side: {laid}"
    );
}

/// `CHROME-626`: on a desktop, the check of the recovery words sets its two
/// fields side by side. Each stays inside its half of the face, and the gap
/// of the mockup parts them.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
#[cfg_attr(
    feature = "firefox",
    ignore = "sets the size of the screen through the DevTools Protocol, which Firefox does not speak"
)]
async fn the_desktop_check_of_the_words_sets_its_fields_apart() {
    let page = Page::home(Arc::new(Relay::start().await)).await;
    page.browser
        .cdp(
            "Emulation.setDeviceMetricsOverride",
            json!({ "width": 1280, "height": 660, "deviceScaleFactor": 1, "mobile": false }),
        )
        .await;
    set_up(&page, &unique("Ada")).await;
    follow(&page, ".ambre-words-continue").await;
    let laid = page
        .browser
        .script(
            "const box = (selector) => document.querySelector(selector).getBoundingClientRect(); \
             const face = box('.ambre-words-check'); \
             const a = document.getElementById('ambre-check-first').closest('.ambre-inp').getBoundingClientRect(); \
             const b = document.getElementById('ambre-check-second').closest('.ambre-inp').getBoundingClientRect(); \
             return { \
               row: Math.abs(a.top - b.top) < 1, \
               gap: b.left - a.right, \
               inside: a.left >= face.left - 1 && b.right <= face.right + 1, \
               boxes: [[a.left, a.right], [b.left, b.right], [face.left, face.right]] };",
            json!([]),
        )
        .await;
    assert_eq!(laid["row"], Value::Bool(true), "fields stacked: {laid}");
    assert_eq!(laid["inside"], Value::Bool(true), "out of the face: {laid}");
    let gap = laid["gap"].as_f64().expect("a gap in pixels");
    assert!(gap >= 11.0, "the fields touch: {laid}");
}
