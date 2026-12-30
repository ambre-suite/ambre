use serde_json::{Value, json};

use crate::page::{Page, STEP};
use crate::toile::tests::{invite_second, open_board_of};

const ENTER: &str = "\u{E007}";
const ESCAPE: &str = "\u{E00C}";
const TAB: &str = "\u{E004}";
const LEFT: &str = "\u{E012}";
const UP: &str = "\u{E013}";
const RIGHT: &str = "\u{E014}";
const DOWN: &str = "\u{E015}";
const SHIFT: &str = "\u{E008}";
const CONTROL: &str = "\u{E009}";
const HOME: &str = "\u{E011}";
const F4: &str = "\u{E034}";

/// Puts the focus on the text pipe, where the grid hears the keyboard. A
/// click in the grid does the same.
async fn focus_grid(page: &Page) {
    page.browser
        .script("document.querySelector('.ambre-input').focus();", json!([]))
        .await;
}

/// Presses and releases each key of `keys` in turn.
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

/// Types `text`, one character after the other.
async fn type_text(page: &Page, text: &str) {
    let keys: Vec<String> = text.chars().map(String::from).collect();
    press(page, &keys.iter().map(String::as_str).collect::<Vec<_>>()).await;
}

/// Presses `key` with `modifier` held.
async fn chord(page: &Page, modifier: &str, key: &str) {
    page.browser
        .perform(json!([{ "type": "key", "id": "keyboard", "actions": [
            { "type": "keyDown", "value": modifier },
            { "type": "keyDown", "value": key },
            { "type": "keyUp", "value": key },
            { "type": "keyUp", "value": modifier },
        ]}]))
        .await;
}

/// Selects the cell `col` columns right of `A1` and `row` rows below it,
/// with the keyboard alone: `Ctrl+Home`, then the arrows. The first step
/// down makes `Ctrl+Home` a move even from `A1`, since a selection that
/// stays put is not announced again.
async fn go_to(page: &Page, col: usize, row: usize) {
    focus_grid(page).await;
    press(page, &[DOWN]).await;
    chord(page, CONTROL, HOME).await;
    let keys: Vec<&str> = std::iter::repeat_n(RIGHT, col)
        .chain(std::iter::repeat_n(DOWN, row))
        .collect();
    if !keys.is_empty() {
        press(page, &keys).await;
    }
}

/// Waits until the cell at (`col`, `row`) reads `heard` in the live
/// region, selecting it again until it does. A value from the Logic thread
/// or from a peer lands a few frames after its gesture. The live region
/// speaks only on a move.
async fn wait_cell(page: &Page, col: usize, row: usize, heard: &str) {
    let deadline = std::time::Instant::now() + STEP;
    loop {
        go_to(page, col, row).await;
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        let said = page.announced().await;
        if said == heard {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the grid said {said:?}, not {heard:?}"
        );
    }
}

/// Waits until the status bar totals of the two cells right of (`col`,
/// `row`) hold `total`, selecting them again until they do. The totals
/// are the one place the page shows a computed value as text.
async fn wait_totals(page: &Page, col: usize, row: usize, total: &str) {
    let deadline = std::time::Instant::now() + STEP;
    loop {
        go_to(page, col, row).await;
        chord(page, SHIFT, RIGHT).await;
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        let shown = page
            .browser
            .script(
                "const s = document.querySelector('.statusbar-stats'); \
                 return s ? s.textContent : '';",
                json!([]),
            )
            .await;
        let shown = shown.as_str().unwrap_or_default().to_owned();
        if shown.contains(total) {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the status bar showed {shown:?}, not {total:?}"
        );
    }
}

/// Waits until the clipboard holds the ownership token a grid copy
/// publishes once the Logic thread answered it. A paste sent before that
/// races the copy, which no user waiting for the copy meets. Chrome holds
/// the token under its `web ` type. Firefox refuses that type, so the token
/// rides in the HTML table of the copy (`UI-THREAD-061`).
async fn wait_copied(page: &Page) {
    let deadline = std::time::Instant::now() + STEP;
    loop {
        let held = page
            .browser
            .script_async(
                "const done = arguments[0]; \
                 navigator.clipboard.read() \
                   .then(async items => { \
                     const types = items.flatMap(i => i.types); \
                     if (types.includes('web application/x-ambre-token')) return 'token'; \
                     const item = items.find(i => i.types.includes('text/html')); \
                     if (!item) return types; \
                     const html = await (await item.getType('text/html')).text(); \
                     return html.includes('<!--ambre-token:') ? 'token' : types; \
                   }) \
                   .then(done) \
                   .catch(e => done(e.name));",
                json!([]),
            )
            .await;
        if held == json!("token") {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the clipboard holds {held}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
}

/// Waits until the name box of the formula bar reads `cell`. The box
/// follows the active cell on the next frame.
async fn wait_name_box(page: &Page, cell: &str) {
    page.browser
        .wait_for(
            &format!("the name box on {cell}"),
            &format!(
                "const n = document.querySelector('.name-box'); \
                 return !!n && n.value === {};",
                Value::String(cell.to_owned())
            ),
            STEP,
        )
        .await;
}

/// `TRAME-UI-160`, `TRAME-UI-161`, `TRAME-UI-171`: a value typed and
/// committed by `Enter` lands in its cell and moves the selection down. A
/// value committed by `Tab` moves it right.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn a_typed_value_commits_with_enter_and_with_tab() {
    let page = Page::new_document("trame").await;
    go_to(&page, 0, 0).await;
    page.wait_announced("A1, empty").await;
    type_text(&page, "42").await;
    press(&page, &[ENTER]).await;
    page.wait_announced("A2, empty").await;
    type_text(&page, "7").await;
    press(&page, &[TAB]).await;
    page.wait_announced("B2, empty").await;
    wait_cell(&page, 0, 0, "A1, 42").await;
    wait_cell(&page, 0, 1, "A2, 7").await;
}

/// `TRAME-UI-165`: `Escape` closes the session and leaves the cell as it
/// was stored, in the grid and in the formula bar.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn escape_leaves_the_cell_as_it_was_stored() {
    let page = Page::new_document("trame").await;
    go_to(&page, 0, 0).await;
    type_text(&page, "42").await;
    press(&page, &[ENTER]).await;
    wait_cell(&page, 0, 0, "A1, 42").await;
    type_text(&page, "7").await;
    press(&page, &[ESCAPE]).await;
    page.wait_announced("A1, 42").await;
    page.browser
        .wait_for(
            "the formula bar back on the stored value",
            "return document.getElementById('ambre-formula-input').value === '42';",
            STEP,
        )
        .await;
    // Moving away and back reads the cell afresh: the cancelled 7 never landed.
    press(&page, &[DOWN]).await;
    page.wait_announced("A2, empty").await;
    wait_cell(&page, 0, 0, "A1, 42").await;
}

/// `TRAME-UI-188`, `TRAME-UI-190`, `CHROME-027`: with a value in `B2`, `Shift+F10` opens
/// the grid menu at that cell, with the focus on its first entry. Four
/// presses of the down arrow pass the clipboard entries, the plain paste
/// last (`TRAME-UI-174`), and reach Insert a row above. Enter runs it.
/// The value moves down to `B3`, and the focus returns to the grid. An
/// arrow that reached the grid would insert the row under `B2` instead.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn the_menu_key_opens_the_grid_menu_and_runs_an_entry() {
    const F10: &str = "\u{E03A}";
    let page = Page::new_document("trame").await;
    go_to(&page, 1, 1).await;
    type_text(&page, "42").await;
    press(&page, &[ENTER]).await;
    wait_cell(&page, 1, 1, "B2, 42").await;
    // The pointer rests far from where the menu opens: a browser that
    // fires a hover on the entry under a resting pointer moves no focus.
    page.browser
        .perform(json!([{ "type": "pointer", "id": "mouse",
            "parameters": { "pointerType": "mouse" }, "actions": [
                { "type": "pointerMove", "x": 2, "y": 2 },
            ] }]))
        .await;

    // The menu flips upward where the window is too short for it. The
    // test reads its left edge alone, and the host tier holds the point.
    chord(&page, SHIFT, F10).await;
    page.browser
        .wait_for(
            "the focus on the first entry of the menu, over the grid",
            "const a = document.activeElement; \
             const m = document.querySelector('.ambre-ctx-menu'); \
             const c = document.getElementById('ambre-canvas').getBoundingClientRect(); \
             if (!m || !a || !a.closest('.ambre-ctx-menu') || !a.textContent.includes('Cut')) \
               return false; \
             const r = m.getBoundingClientRect(); \
             return r.left > c.left && r.left < c.right;",
            STEP,
        )
        .await;
    // The arrow walks the entries one by one, however many stand before the rows.
    let mut reached = false;
    for _ in 0..12 {
        press(&page, &[DOWN]).await;
        let on_it = page
            .browser
            .script(
                "const a = document.activeElement; \
                 return !!a && !!a.closest('.ambre-ctx-menu') \
                   && a.textContent.includes('Insert a row above');",
                json!([]),
            )
            .await;
        if on_it == json!(true) {
            reached = true;
            break;
        }
    }
    assert!(reached, "the arrow never reaches Insert a row above");
    press(&page, &[ENTER]).await;
    page.browser
        .wait_for(
            "the menu closed, and the focus back on the grid",
            "const a = document.activeElement; \
             return !document.querySelector('.ambre-ctx-menu') && !!a \
               && a !== document.body && !a.closest('.ambre-ctx-menu');",
            STEP,
        )
        .await;
    wait_cell(&page, 1, 2, "B3, 42").await;
}

/// `TRAME-UI-182`, `TRAME-UI-091`: with no session open, each arrow moves
/// the active cell one cell its way, and `Tab` one column right. The live
/// region and the name box both follow it.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn the_arrows_and_tab_move_the_active_cell() {
    let page = Page::new_document("trame").await;
    go_to(&page, 0, 0).await;
    page.wait_announced("A1, empty").await;
    for (key, cell) in [
        (RIGHT, "B1"),
        (DOWN, "B2"),
        (LEFT, "A2"),
        (UP, "A1"),
        (TAB, "B1"),
        (TAB, "C1"),
    ] {
        press(&page, &[key]).await;
        page.wait_announced(&format!("{cell}, empty")).await;
        wait_name_box(&page, cell).await;
    }
}

/// `TRAME-UI-052`, `TRAME-151`: each commit is one undo item, so `Ctrl+Z`
/// takes back the last edit alone, and `Ctrl+Y` brings it back.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn undo_takes_back_one_edit_and_redo_brings_it_back() {
    let page = Page::new_document("trame").await;
    go_to(&page, 0, 0).await;
    type_text(&page, "1").await;
    press(&page, &[ENTER]).await;
    wait_cell(&page, 0, 0, "A1, 1").await;
    type_text(&page, "2").await;
    press(&page, &[ENTER]).await;
    wait_cell(&page, 0, 0, "A1, 2").await;

    chord(&page, CONTROL, "z").await;
    wait_cell(&page, 0, 0, "A1, 1").await;
    chord(&page, CONTROL, "y").await;
    wait_cell(&page, 0, 0, "A1, 2").await;
}

/// `TRAME-UI-061`: a range copied with `Ctrl+C` and pasted with `Ctrl+V`
/// lands in the same sheet, its formula shifted by the paste offset. The
/// pasted formula computes from the pasted value.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn a_copied_range_pastes_with_its_formula_shifted() {
    let page = Page::new_document("trame").await;
    page.browser.permit("clipboard-read").await;
    go_to(&page, 0, 0).await;
    type_text(&page, "21").await;
    press(&page, &[TAB]).await;
    type_text(&page, "=A1*2").await;
    press(&page, &[ENTER]).await;
    wait_cell(&page, 1, 0, "B1, =A1*2").await;

    go_to(&page, 0, 0).await;
    chord(&page, SHIFT, RIGHT).await;
    chord(&page, CONTROL, "c").await;
    wait_copied(&page).await;
    go_to(&page, 0, 2).await;
    page.wait_announced("A3, empty").await;
    chord(&page, CONTROL, "v").await;
    wait_cell(&page, 0, 2, "A3, 21").await;
    wait_cell(&page, 1, 2, "B3, =A3*2").await;
    wait_totals(&page, 0, 2, "Sum 63").await;
}

/// `TRAME-391`, `TRAME-385`: a value cut with `Ctrl+X` and pasted with
/// `Ctrl+V` moves. The formula that read it follows, and one `Ctrl+Z` puts
/// both back.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn a_cut_value_moves_with_the_formula_that_reads_it() {
    let page = Page::new_document("trame").await;
    page.browser.permit("clipboard-read").await;
    go_to(&page, 0, 0).await;
    type_text(&page, "21").await;
    press(&page, &[TAB]).await;
    type_text(&page, "=A1*2").await;
    press(&page, &[ENTER]).await;
    wait_cell(&page, 1, 0, "B1, =A1*2").await;

    go_to(&page, 0, 0).await;
    chord(&page, CONTROL, "x").await;
    wait_copied(&page).await;
    go_to(&page, 0, 2).await;
    page.wait_announced("A3, empty").await;
    chord(&page, CONTROL, "v").await;
    wait_cell(&page, 0, 2, "A3, 21").await;
    wait_cell(&page, 1, 0, "B1, =A3*2").await;
    wait_cell(&page, 0, 0, "A1, empty").await;

    chord(&page, CONTROL, "z").await;
    wait_cell(&page, 0, 0, "A1, 21").await;
    wait_cell(&page, 1, 0, "B1, =A1*2").await;
    wait_cell(&page, 0, 2, "A3, empty").await;
}

/// `TRAME-UI-255`, `TRAME-UI-256`, `TRAME-367`: `F4` turns the reference at
/// the caret, in the cell and in the formula bar, and the page keeps the
/// key. A copy then holds the anchored row and moves the relative column.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn f4_anchors_a_reference_and_a_copy_holds_it() {
    let page = Page::new_document("trame").await;
    page.browser.permit("clipboard-read").await;
    go_to(&page, 0, 0).await;
    type_text(&page, "21").await;
    press(&page, &[TAB]).await;
    type_text(&page, "=2*A1").await;
    press(&page, &[F4, F4, ENTER]).await;
    wait_cell(&page, 1, 0, "B1, =2*A$1").await;
    chord(&page, CONTROL, "c").await;
    wait_copied(&page).await;
    go_to(&page, 2, 2).await;
    page.wait_announced("C3, empty").await;
    chord(&page, CONTROL, "v").await;
    wait_cell(&page, 2, 2, "C3, =2*B$1").await;

    go_to(&page, 0, 4).await;
    page.wait_announced("A5, empty").await;
    page.browser
        .script(
            "document.getElementById('ambre-formula-input').focus();",
            json!([]),
        )
        .await;
    type_text(&page, "=A1+B1").await;
    for (turned, caret) in [("=A1+$B$1", 8), ("=A1+B$1", 7)] {
        press(&page, &[F4]).await;
        page.browser
            .wait_for(
                "the reference turned in the bar, the caret after it",
                &format!(
                    "const i = document.getElementById('ambre-formula-input'); \
                     return i.value === '{turned}' && i.selectionStart === {caret} \
                       && i.selectionEnd === {caret};"
                ),
                STEP,
            )
            .await;
    }
    press(&page, &[ENTER]).await;
    wait_cell(&page, 0, 4, "A5, =A1+B$1").await;
}

/// Holds each frame the page asks for, until [`release_the_frames`].
async fn hold_the_frames(page: &Page) {
    page.browser
        .script(
            "const next = window.requestAnimationFrame.bind(window); \
             const held = []; \
             window.requestAnimationFrame = (f) => held.push(f); \
             window.releaseFrames = () => { \
               window.requestAnimationFrame = next; \
               held.forEach((f) => next(f)); \
             };",
            json!([]),
        )
        .await;
    // The frame asked for before the hold still runs. The next ones wait.
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
}

/// Runs the frames held, and lets the next ones run.
async fn release_the_frames(page: &Page) {
    page.browser
        .script("window.releaseFrames();", json!([]))
        .await;
}

/// Presses the tab at `index`.
async fn press_tab(page: &Page, index: usize) {
    page.browser
        .script(
            "document.querySelectorAll('button.tab')[arguments[0]].click();",
            json!([index]),
        )
        .await;
}

/// `TRAME-UI-278`: the page draws no frame from the first character typed in
/// the formula bar to a key pressed in the grid. The formula still lands on the
/// cell the bar was on.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn a_commit_of_the_bar_lands_with_no_frame_before_the_next_key() {
    let page = Page::new_document("trame").await;
    go_to(&page, 0, 4).await;
    page.wait_announced("A5, empty").await;
    hold_the_frames(&page).await;
    page.browser
        .script(
            "document.getElementById('ambre-formula-input').focus();",
            json!([]),
        )
        .await;
    type_text(&page, "=A1+B1").await;
    press(&page, &[F4, F4, ENTER]).await;
    focus_grid(&page).await;
    press(&page, &[DOWN]).await;
    release_the_frames(&page).await;
    wait_cell(&page, 0, 4, "A5, =A1+B$1").await;
}

/// `TRAME-UI-279`: `Enter` in the bar, then another tab, with no frame between
/// them. The formula lands on the sheet it was typed on, and the other sheet
/// stays empty.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn a_commit_of_the_bar_lands_before_a_tab_switch() {
    let page = Page::new_document("trame").await;
    go_to(&page, 0, 4).await;
    page.wait_announced("A5, empty").await;
    page.browser
        .script("document.querySelector('.tab-add').click();", json!([]))
        .await;
    page.browser
        .wait_for(
            "the second tab",
            "return document.querySelectorAll('button.tab').length === 2;",
            STEP,
        )
        .await;
    press_tab(&page, 0).await;
    page.browser
        .wait_for(
            "the first tab, active",
            "return document.querySelectorAll('button.tab')[0].classList.contains('active');",
            STEP,
        )
        .await;
    go_to(&page, 0, 4).await;
    page.wait_announced("A5, empty").await;
    hold_the_frames(&page).await;
    page.browser
        .script(
            "document.getElementById('ambre-formula-input').focus();",
            json!([]),
        )
        .await;
    type_text(&page, "=1+2").await;
    press(&page, &[ENTER]).await;
    press_tab(&page, 1).await;
    release_the_frames(&page).await;
    page.browser
        .wait_for(
            "the second tab, active",
            "return document.querySelectorAll('button.tab')[1].classList.contains('active');",
            STEP,
        )
        .await;
    wait_cell(&page, 0, 4, "A5, empty").await;
    press_tab(&page, 0).await;
    wait_cell(&page, 0, 4, "A5, =1+2").await;
}

/// Writes `21` and `=A1*2` in `A1:B1`, and copies the two cells.
async fn copy_a_formula(page: &Page) {
    page.browser.permit("clipboard-read").await;
    go_to(page, 0, 0).await;
    type_text(page, "21").await;
    press(page, &[TAB]).await;
    type_text(page, "=A1*2").await;
    press(page, &[ENTER]).await;
    wait_cell(page, 1, 0, "B1, =A1*2").await;
    go_to(page, 0, 0).await;
    chord(page, SHIFT, RIGHT).await;
    chord(page, CONTROL, "c").await;
    wait_copied(page).await;
}

/// Holds the answer of each clipboard read of the page for one second.
async fn slow_the_reads(page: &Page) {
    page.browser
        .script(
            "const read = navigator.clipboard.read.bind(navigator.clipboard); \
             navigator.clipboard.read = async () => { \
               const items = await read(); \
               await new Promise(done => setTimeout(done, 1000)); \
               return items; };",
            json!([]),
        )
        .await;
}

/// Pastes at `A3`, and moves to `A1` at once. The keys of one driver call
/// follow each other within a few milliseconds.
async fn paste_and_leave(page: &Page) {
    go_to(page, 0, 2).await;
    page.wait_announced("A3, empty").await;
    slow_the_reads(page).await;
    page.browser
        .perform(json!([{ "type": "key", "id": "keyboard", "actions": [
            { "type": "keyDown", "value": CONTROL },
            { "type": "keyDown", "value": "v" },
            { "type": "keyUp", "value": "v" },
            { "type": "keyDown", "value": HOME },
            { "type": "keyUp", "value": HOME },
            { "type": "keyUp", "value": CONTROL },
        ]}]))
        .await;
    // Past the held read, so a paste it still decides has landed.
    tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
}

/// `UI-THREAD-083`: a paste lands in the cell where the user pressed
/// `Ctrl+V`. The cursor leaves that cell at once, and the browser is slow to
/// read the clipboard.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn a_paste_lands_where_it_was_pressed() {
    let page = Page::new_document("trame").await;
    copy_a_formula(&page).await;
    paste_and_leave(&page).await;
    wait_cell(&page, 0, 2, "A3, 21").await;
    wait_cell(&page, 1, 2, "B3, =A3*2").await;
}

/// `UI-THREAD-083`: the same for the copy of another Ambre tab, taken after a
/// copy of this one. The page reads that copy back, so the move to `A1` comes
/// before the answer. The copy stands on the clipboard as another tab writes
/// it: the mirror, and the HTML behind the token of that tab.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn a_paste_of_another_tabs_copy_lands_where_it_was_pressed() {
    let page = Page::new_document("trame").await;
    copy_a_formula(&page).await;
    page.browser.permit("clipboard-write").await;
    let written = page
        .browser
        .script_async(
            "const done = arguments[0]; \
             const of = (type, text) => new Blob([text], { type }); \
             navigator.clipboard.write([new ClipboardItem({ \
                 'text/plain': of('text/plain', '77'), \
                 'text/html': of('text/html', \
                   '<!--ambre-token:another-tab--><table><tr><td>77</td></tr></table>'), \
               })]).then(() => done('written'), e => done(e.name));",
            json!([]),
        )
        .await;
    assert_eq!(written, json!("written"));
    paste_and_leave(&page).await;
    wait_cell(&page, 0, 2, "A3, 77").await;
    wait_cell(&page, 0, 0, "A1, 21").await;
}

/// `UI-THREAD-084`: with the Logic thread busy, a second copy has no payload
/// yet. A paste then says so, and never inserts the copy before it.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
#[cfg_attr(
    feature = "firefox",
    ignore = "pauses a worker through the DevTools Protocol, which Firefox does not speak"
)]
async fn a_paste_before_the_copy_is_ready_says_so() {
    let page = Page::new_document("trame").await;
    copy_a_formula(&page).await;
    go_to(&page, 1, 0).await;
    page.wait_announced("B1, =A1*2").await;
    let paused = crate::busy::pause_logic(&page).await;
    chord(&page, CONTROL, "c").await;
    press(&page, &[DOWN, DOWN]).await;
    chord(&page, CONTROL, "v").await;
    page.wait_toast("The copy is not ready yet.").await;
    page.resume_worker(paused).await;
    wait_copied(&page).await;
    wait_cell(&page, 1, 2, "B3, empty").await;
    chord(&page, CONTROL, "v").await;
    wait_cell(&page, 1, 2, "B3, =A3*2").await;
}

/// `TRAME-221`: two users in two browsers. A formula one types computes
/// from a value the other types. Then both edit two cells at once, the
/// second one's Sync worker paused so the two edits cross. Both screens
/// end on the same text and the same computed value.
///
/// The first commit writes row 3, so rows 1 to 3 exist before the two
/// edits cross. Two first writes in one new row split it (`TRAME-261`).
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
#[cfg_attr(
    feature = "firefox",
    ignore = "pauses a worker through the DevTools Protocol, which Firefox does not speak"
)]
async fn two_peers_typing_at_once_converge_on_both_screens() {
    let alice = Page::new_document("trame").await;
    go_to(&alice, 2, 2).await;
    type_text(&alice, "0").await;
    press(&alice, &[ENTER]).await;
    wait_cell(&alice, 2, 2, "C3, 0").await;
    let bob = invite_second(&alice).await;
    open_board_of(&bob, &alice).await;
    wait_cell(&bob, 2, 2, "C3, 0").await;

    // Bob's formula reads a cell Alice has not typed yet.
    go_to(&bob, 1, 0).await;
    type_text(&bob, "=A1*2").await;
    press(&bob, &[ENTER]).await;
    wait_cell(&alice, 1, 0, "B1, =A1*2").await;
    go_to(&alice, 0, 0).await;
    type_text(&alice, "21").await;
    press(&alice, &[ENTER]).await;
    wait_cell(&bob, 0, 0, "A1, 21").await;
    // B1 reads 42 on both screens.
    wait_totals(&bob, 1, 0, "Sum 42").await;
    wait_totals(&alice, 1, 0, "Sum 42").await;

    let sync = bob.worker("ambre-sync").await;
    let paused = bob.pause_worker(&sync).await;
    go_to(&bob, 0, 1).await;
    type_text(&bob, "5").await;
    press(&bob, &[ENTER]).await;
    go_to(&alice, 1, 1).await;
    type_text(&alice, "=A2+A1").await;
    press(&alice, &[ENTER]).await;
    wait_cell(&bob, 0, 1, "A2, 5").await;
    wait_cell(&alice, 1, 1, "B2, =A2+A1").await;
    bob.resume_worker(paused).await;

    for page in [&alice, &bob] {
        wait_cell(page, 0, 1, "A2, 5").await;
        wait_cell(page, 1, 1, "B2, =A2+A1").await;
        // A2 is 5 and B2 is 26.
        wait_totals(page, 0, 1, "Sum 31").await;
    }

    // Two first writes in one new row: row 4 exists on neither screen yet.
    // Each peer adds it under the uid the line before derives, so both
    // values land on row 4 and none moves down a row (`TRAME-261`).
    let paused = bob.pause_worker(&sync).await;
    go_to(&bob, 0, 3).await;
    type_text(&bob, "7").await;
    press(&bob, &[ENTER]).await;
    go_to(&alice, 1, 3).await;
    type_text(&alice, "8").await;
    press(&alice, &[ENTER]).await;
    wait_cell(&bob, 0, 3, "A4, 7").await;
    wait_cell(&alice, 1, 3, "B4, 8").await;
    bob.resume_worker(paused).await;

    for page in [&alice, &bob] {
        wait_cell(page, 0, 3, "A4, 7").await;
        wait_cell(page, 1, 3, "B4, 8").await;
    }
}

/// Runs the entry `label` of the grid menu on the active cell, with the
/// keyboard alone.
async fn run_menu_entry(page: &Page, label: &str) {
    const F10: &str = "\u{E03A}";
    page.browser
        .perform(json!([{ "type": "pointer", "id": "mouse",
            "parameters": { "pointerType": "mouse" }, "actions": [
                { "type": "pointerMove", "x": 2, "y": 2 },
            ] }]))
        .await;
    chord(page, SHIFT, F10).await;
    page.browser
        .wait_for(
            "the focus in the grid menu",
            "const a = document.activeElement; \
             return !!a && !!a.closest('.ambre-ctx-menu');",
            STEP,
        )
        .await;
    for _ in 0..40 {
        let focused = page
            .browser
            .script("return document.activeElement.textContent;", json!([]))
            .await;
        if focused.as_str().unwrap_or_default().contains(label) {
            press(page, &[ENTER]).await;
            return;
        }
        press(page, &[DOWN]).await;
    }
    panic!("the grid menu has no entry {label:?}");
}

/// `TRAME-UI-160`, `TRAME-UI-176`, `TRAME-UI-286`: Alice types in a cell while Bob, in
/// another browser, inserts a row above it. Her text lands on the row she
/// chose. She types again, and Bob deletes that row. Her text stays in the
/// editor with a toast, and `Enter` writes it on no other row. Her selection
/// then follows a last insert.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_text_follows_its_row_when_a_peer_moves_or_deletes_it() {
    let alice = Page::new_document("trame").await;
    for (row, text) in ["one", "two", "three", "four"].iter().enumerate() {
        go_to(&alice, 1, row).await;
        type_text(&alice, text).await;
        press(&alice, &[ENTER]).await;
    }
    wait_cell(&alice, 1, 3, "B4, four").await;
    let bob = invite_second(&alice).await;
    open_board_of(&bob, &alice).await;
    wait_cell(&bob, 1, 3, "B4, four").await;

    go_to(&alice, 1, 2).await;
    type_text(&alice, "new").await;
    go_to(&bob, 0, 0).await;
    run_menu_entry(&bob, "Insert a row above").await;
    wait_cell(&bob, 1, 3, "B4, three").await;
    wait_name_box(&alice, "B4").await;
    press(&alice, &[ENTER]).await;
    wait_cell(&bob, 1, 3, "B4, new").await;
    wait_cell(&bob, 1, 2, "B3, two").await;

    go_to(&alice, 1, 3).await;
    type_text(&alice, "lost").await;
    go_to(&bob, 1, 3).await;
    run_menu_entry(&bob, "Delete row").await;
    alice.wait_toast("still in the editor").await;
    press(&alice, &[ENTER]).await;
    press(&alice, &[ENTER]).await;
    press(&alice, &[ESCAPE]).await;
    for page in [&alice, &bob] {
        wait_cell(page, 1, 2, "B3, two").await;
        wait_cell(page, 1, 3, "B4, four").await;
        wait_cell(page, 1, 4, "B5, empty").await;
    }

    // With no editor open, the selection follows its row too.
    go_to(&alice, 1, 2).await;
    wait_name_box(&alice, "B3").await;
    go_to(&bob, 0, 0).await;
    run_menu_entry(&bob, "Insert a row above").await;
    wait_name_box(&alice, "B4").await;
}

/// The corner of the header of column A where a filter draws its funnel.
async fn funnel_corner(page: &Page) -> image::RgbImage {
    let shot = page.canvas_shot().await;
    image::imageops::crop_imm(&shot, 112, 4, 18, 18).to_image()
}

/// Waits until the funnel corner reads as `is` says, and answers it.
async fn wait_corner(page: &Page, is: impl Fn(&image::RgbImage) -> bool) -> image::RgbImage {
    let deadline = std::time::Instant::now() + STEP;
    loop {
        let corner = funnel_corner(page).await;
        if is(&corner) {
            return corner;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the header of column A never drew what was expected"
        );
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
}

/// `TRAME-UI-251`: a workbook opened with a filter on shows the funnel. Rows
/// hidden with no sign of it would read as lost.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_workbook_opened_with_a_filter_on_shows_the_funnel() {
    let page = Page::new_document("trame").await;
    go_to(&page, 0, 0).await;
    type_text(&page, "fruit\u{E007}pear\u{E007}fig\u{E007}").await;
    wait_cell(&page, 0, 0, "A1, fruit").await;
    let bare = funnel_corner(&page).await;
    page.command("Filter the column").await;
    page.browser
        .wait_for(
            "the values of the column",
            "const l = [...document.querySelectorAll('.ambre-filter-value')] \
               .find(l => l.textContent.trim() === 'fig'); \
             if (!l) return false; l.querySelector('input').click(); return true;",
            STEP,
        )
        .await;
    page.browser
        .script(
            "document.querySelector('.ambre-filter-actions .primary').click();",
            json!([]),
        )
        .await;
    let funnel = wait_corner(&page, |corner| *corner != bare).await;
    page.reopen().await;
    wait_corner(&page, |corner| *corner == funnel).await;
}

/// Presses the canvas at `y` pixels under its top edge, in the first column,
/// and gives the cell the name box then names.
async fn press_row_at(page: &Page, y: f64) -> String {
    let (left, top) = page.canvas_origin().await;
    page.browser
        .perform(json!([{ "type": "pointer", "id": "mouse",
            "parameters": { "pointerType": "mouse" }, "actions": [
            { "type": "pointerMove", "duration": 0, "x": (left + 80.0) as i64,
              "y": (top + y) as i64 },
            { "type": "pointerDown", "button": 0 },
            { "type": "pointerUp", "button": 0 },
        ]}]))
        .await;
    // Two presses close in time open the editor on a cell.
    tokio::time::sleep(std::time::Duration::from_millis(700)).await;
    let name = page
        .browser
        .script(
            "return document.querySelector('.name-box').value;",
            json!([]),
        )
        .await;
    name.as_str().unwrap_or_default().to_owned()
}

/// The bottom edge of the first row, in pixels under the top of the canvas,
/// found with presses alone: the last one that selects `A1`.
async fn first_row_bottom(page: &Page) -> u32 {
    let (mut inside, mut under) = (30, 330);
    while under - inside > 1 {
        let middle = u32::midpoint(inside, under);
        if press_row_at(page, f64::from(middle)).await == "A1" {
            inside = middle;
        } else {
            under = middle;
        }
    }
    inside
}

/// `TRAME-UI-272`: a text wrapped in the panel grows its row. A press just
/// under the row selects the next one, and a reload finds the same height.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn a_wrapped_row_grows_and_a_press_under_it_hits_the_next_row() {
    let page = Page::new_document("trame").await;
    go_to(&page, 0, 0).await;
    type_text(
        &page,
        "several words that a narrow column breaks into lines",
    )
    .await;
    press(&page, &[ENTER]).await;
    page.wait_announced("A2, empty").await;
    let plain = first_row_bottom(&page).await;
    go_to(&page, 0, 0).await;
    for step in [
        "const b = document.querySelector('.ambre-wrap button'); \
         if (!b) return false; b.click(); return true;",
        "const r = [...document.querySelectorAll('.ambre-wrap [role=menuitemradio]')] \
           .find(r => r.textContent.trim() === 'Wrap'); \
         if (!r) return false; r.click(); return true;",
    ] {
        page.browser
            .wait_for("the wrapping of the panel", step, STEP)
            .await;
    }
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    let grown = first_row_bottom(&page).await;
    assert!(
        grown >= plain + 40,
        "from {plain} to {grown}: two lines more"
    );
    assert_eq!(press_row_at(&page, f64::from(grown + 13)).await, "A2");
    page.reopen().await;
    assert_eq!(first_row_bottom(&page).await, grown);
    assert_eq!(press_row_at(&page, f64::from(grown + 13)).await, "A2");
}

const ALT: &str = "\u{E00A}";

/// Presses `key` with every key of `held` down.
async fn chord_of(page: &Page, held: &[&str], key: &str) {
    let down = |k: &&str| json!({ "type": "keyDown", "value": k });
    let up = |k: &&str| json!({ "type": "keyUp", "value": k });
    let actions: Vec<Value> = held
        .iter()
        .chain([&key])
        .map(down)
        .chain([&key].into_iter().chain(held.iter().rev()).map(up))
        .collect();
    page.browser
        .perform(json!([{ "type": "key", "id": "keyboard", "actions": actions }]))
        .await;
}

/// Waits until the button `label` of the context panel reads `pressed`.
async fn wait_pressed(page: &Page, label: &str, pressed: &str) {
    page.browser
        .wait_for(
            &format!("{label} pressed: {pressed}"),
            &format!(
                "const b = document.querySelector('.ambre-ctx-section [aria-label=\"{label}\"]'); \
                 return !!b && b.getAttribute('aria-pressed') === '{pressed}';"
            ),
            STEP,
        )
        .await;
}

/// `TRAME-UI-290`: `Ctrl+B` and `Ctrl+I` pressed in the grid style the
/// active cell. Pressed again once the selection left and came back, each
/// takes its style off.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn the_bold_and_italic_chords_style_the_cell_and_take_it_back() {
    let page = Page::new_document("trame").await;
    go_to(&page, 1, 1).await;
    type_text(&page, "word").await;
    press(&page, &[ENTER]).await;
    for (key, label) in [("b", "Bold"), ("i", "Italic")] {
        for (after, away) in [("true", "false"), ("false", "false")] {
            go_to(&page, 1, 1).await;
            wait_name_box(&page, "B2").await;
            chord(&page, CONTROL, key).await;
            wait_pressed(&page, label, after).await;
            go_to(&page, 3, 3).await;
            wait_name_box(&page, "D4").await;
            wait_pressed(&page, label, away).await;
            go_to(&page, 1, 1).await;
            wait_name_box(&page, "B2").await;
            wait_pressed(&page, label, after).await;
        }
    }
}

/// `CHROME-457`: `Alt+S` and `Alt+Shift+S` pressed in the grid sort the
/// selection one way, then the other.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn the_sort_chords_sort_the_selection_of_the_grid() {
    let page = Page::new_document("trame").await;
    go_to(&page, 0, 0).await;
    for text in ["pear", "fig", "plum"] {
        type_text(&page, text).await;
        press(&page, &[ENTER]).await;
    }
    for (held, first, last) in [
        (&[ALT][..], "A1, fig", "A3, plum"),
        (&[ALT, SHIFT][..], "A1, plum", "A3, fig"),
    ] {
        go_to(&page, 0, 0).await;
        chord(&page, SHIFT, DOWN).await;
        chord(&page, SHIFT, DOWN).await;
        wait_name_box(&page, "A1:A3").await;
        chord_of(&page, held, "s").await;
        wait_cell(&page, 0, 0, first).await;
        wait_cell(&page, 0, 2, last).await;
    }
}

/// Presses the middle of the first control `selector` finds, with the mouse.
async fn press_control(page: &Page, selector: &str) {
    let at = page
        .browser
        .wait_for(
            &format!("{selector} on and in view"),
            &format!(
                "const e = document.querySelector({}); \
                 if (!e || e.disabled) return false; \
                 e.scrollIntoView({{ block: 'center' }}); \
                 const r = e.getBoundingClientRect(); \
                 return r.width > 0 && [Math.round(r.x + r.width / 2), \
                   Math.round(r.y + r.height / 2)];",
                Value::String(selector.to_owned())
            ),
            STEP,
        )
        .await;
    page.browser
        .perform(json!([{ "type": "pointer", "id": "mouse",
            "parameters": { "pointerType": "mouse" }, "actions": [
            { "type": "pointerMove", "duration": 0, "x": at[0], "y": at[1] },
            { "type": "pointerDown", "button": 0 },
            { "type": "pointerUp", "button": 0 },
        ]}]))
        .await;
}

/// `TRAME-UI-291`, `TRAME-UI-292`, `TRAME-UI-293`: a block is merged, left,
/// then pressed with the mouse. The panel, the range bar and the cell menu
/// each split it.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn a_merged_block_pressed_alone_splits_from_each_place() {
    let page = Page::new_document("trame").await;
    for place in ["the panel", "the bar", "the menu"] {
        go_to(&page, 0, 0).await;
        chord(&page, SHIFT, RIGHT).await;
        chord(&page, SHIFT, DOWN).await;
        wait_name_box(&page, "A1:B2").await;
        press_control(
            &page,
            ".ambre-range-bar button[aria-label^=\"Merge cells\"]",
        )
        .await;
        // A press far below leaves the block: the selection holds it no more.
        assert_ne!(press_row_at(&page, 232.0).await, "A1", "{place}");
        assert_eq!(press_row_at(&page, 32.0).await, "A1", "{place}");
        match place {
            "the panel" => {
                press_control(
                    &page,
                    "[data-cell-part=merge] [aria-label=\"Merge options\"]",
                )
                .await;
                press_control(&page, ".ambre-split-menu [data-reach*=\"unmerge\"]").await;
            }
            "the bar" => {
                press_control(&page, ".ambre-range-bar button[aria-label^=\"Unmerge\"]").await;
            }
            _ => run_menu_entry(&page, "Unmerge").await,
        }
        wait_name_box(&page, "A1:B2").await;
        // The split reaches the arrows with the cells it freed, a few frames
        // after the selection.
        wait_cell(&page, 1, 1, "B2, empty").await;
    }
}

/// The deltas after which the relay of
/// [`a_newcomer_reads_what_a_member_wrote_alone_past_the_threshold`] asks for
/// a snapshot.
const COMPACT_AFTER: usize = 20;

/// Types `value` in the cells of column `col`, one commit per cell, past the
/// threshold of the relay.
async fn fill_column(page: &Page, col: usize, value: &str) {
    go_to(page, col, 0).await;
    for _ in 0..COMPACT_AFTER * 2 {
        type_text(page, value).await;
        press(page, &[ENTER]).await;
        // One delta per cell: two commits in one pass travel as one.
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    }
    // The snapshot of a pass leaves after the last key, with no sign of it.
    tokio::time::sleep(std::time::Duration::from_secs(8)).await;
}

/// `SYNC-083`, `SRV-496`: nobody is removed. Alice fills a column alone past
/// the threshold, then Bob does, so the relay keeps the snapshot of one of
/// them pending. Bob reloads his page, then Carol opens the workbook for the
/// first time. Both read the two columns to their last cell.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_newcomer_reads_what_a_member_wrote_alone_past_the_threshold() {
    let relay = std::sync::Arc::new(crate::relay::Relay::compacting(COMPACT_AFTER as u64).await);
    let alice = Page::home(relay).await;
    alice
        .sign_in(&format!("belt-{}", uuid::Uuid::new_v4()))
        .await;
    alice.open_new("trame").await;
    let bob = invite_second(&alice).await;
    open_board_of(&bob, &alice).await;
    let carol = invite_second(&alice).await;
    let link = alice.invite_link().await;

    let last = COMPACT_AFTER * 2 - 1;
    let (first, second) = (format!("A{}, 1", last + 1), format!("B{}, 2", last + 1));
    fill_column(&alice, 0, "1").await;
    wait_cell(&bob, 0, last, &first).await;
    alice.browser.goto("about:blank").await;
    fill_column(&bob, 1, "2").await;
    bob.reopen().await;
    wait_cell(&bob, 0, last, &first).await;
    wait_cell(&bob, 1, last, &second).await;
    bob.browser.goto("about:blank").await;

    carol.browser.goto(&format!("{}{link}", carol.origin)).await;
    carol.wait_canvas().await;
    for row in [0, COMPACT_AFTER, last] {
        wait_cell(&carol, 0, row, &format!("A{}, 1", row + 1)).await;
        wait_cell(&carol, 1, row, &format!("B{}, 2", row + 1)).await;
    }
}

#[path = "trame_charts_tests.rs"]
mod charts;

#[path = "trame_pictures_tests.rs"]
mod pictures;
