use serde_json::json;

use crate::page::{Page, STEP, drag, drag_still, key, palette_row_js};
use crate::prose::tests::{RECORD_CLIPBOARD, chord};

/// Draws a rectangle with the shape tool from `a` to `b`, in canvas pixels.
/// Then selects it with the select tool and waits until the board
/// announces it. A drawn shape is not selected by its creation. The draw
/// starts from an empty selection, as a second draw does.
///
/// The release clears the drag's preview, and the shape shows once the
/// Logic thread answers with it. A click before that hits an empty board,
/// as no user could click it. So the click waits for the screen to change
/// on the top edge: geckodriver sends it within the frame of the release.
///
/// The board opens at 75 % (`TOILE-UI-431`). There the stroke of one
/// board pixel is narrower than a screen pixel. A surface of one sample
/// may then draw no pixel of it (`ambre-spec-drawing-surface.md`
/// section 5). The white default fill on the warm ground of the theme
/// then shows the shape.
pub(crate) async fn draw_rect(page: &Page, a: (f64, f64), b: (f64, f64)) {
    let (ox, oy) = page.canvas_origin().await;
    let edge = top_edge(a, b);
    page.focus_canvas().await;
    // A rectangle carries a label, so a key typed over a selected one
    // opens its editor (`TOILE-UI-060`, `TOILE-309`). `Escape` first
    // clears the rectangle a previous draw left selected, so `r` arms
    // the tool.
    page.browser.perform(json!([key("\u{E00C}")])).await;
    page.browser.perform(json!([key("r")])).await;
    // An armed creation tool shows the crosshair (`toile-tools`).
    page.browser
        .wait_for(
            "the shape tool",
            "return document.getElementById('ambre-canvas').style.cursor === 'crosshair';",
            STEP,
        )
        .await;
    wait_bare(page, (ox + a.0, oy + a.1)).await;
    page.browser
        .perform(json!([drag((ox + a.0, oy + a.1), (ox + b.0, oy + b.1), 8)]))
        .await;
    let deadline = std::time::Instant::now() + STEP;
    loop {
        let seen = edge_colors(page, edge).await;
        if shows_shape(&seen) {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the board still shows {seen:?} where the rectangle was drawn"
        );
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    // The new shape is the selection, with Select armed (`TOILE-UI-555`).
    page.wait_announced("Rectangle").await;
}

/// Wait until the page shows its canvas at `at`, a point of the window. The bar
/// of the selection a user just dropped leaves on a later frame, and a press
/// before it lands on the bar.
pub(crate) async fn wait_bare(page: &Page, at: (f64, f64)) {
    let (x, y) = at;
    page.browser
        .wait_for(
            "the bare board where the drag starts",
            &format!("return document.elementFromPoint({x}, {y})?.id === 'ambre-canvas';"),
            STEP,
        )
        .await;
}

/// The middle of the top edge of the rectangle drawn from `a` to `b`, in
/// canvas pixels.
pub(crate) fn top_edge(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    ((a.0 + b.0) / 2.0, a.1.min(b.1))
}

/// The colours of a vertical strip of five pixels centred on `at`, in
/// canvas pixels. The one-pixel stroke of a shape falls in it, wherever
/// the rasteriser rounds its half pixel.
pub(crate) async fn edge_colors(page: &Page, at: (f64, f64)) -> Vec<[u8; 3]> {
    let mut seen = Vec::with_capacity(5);
    for dy in -2..=2 {
        seen.push(page.color_at((at.0, at.1 + f64::from(dy))).await);
    }
    seen
}

/// Whether a strip shows the dark grey stroke of a shape (`#333333`),
/// even spread over two pixels. A grid line (about `#d2d5da`) is too
/// light, and the outline of a selection (about `#b4530b`) is not grey.
/// A strip read before the draw is no reference: the grid moves once the
/// board holds an element.
pub(crate) fn shows_stroke(strip: &[[u8; 3]]) -> bool {
    strip.iter().any(|p| {
        let (lo, hi) = (p.iter().min(), p.iter().max());
        lo.zip(hi)
            .is_some_and(|(lo, hi)| *hi < STROKE_CUT && hi - lo < GREY_SPREAD)
    })
}

/// Whether a strip shows a shape drawn with the default style: its stroke,
/// or its white fill. The preview of a drag is an outline in the colour of
/// the selection, never white, and the ground of the light theme is warm.
pub(crate) fn shows_shape(strip: &[[u8; 3]]) -> bool {
    shows_stroke(strip) || strip.contains(&[255, 255, 255])
}

/// The channel value under which a pixel belongs to a stroke: `#333333`
/// on white, at half coverage, reads about 153.
const STROKE_CUT: u8 = 170;

/// The widest gap between the channels of a grey pixel.
const GREY_SPREAD: u8 = 32;

/// Clicks the canvas at `at`, in canvas pixels.
async fn click(page: &Page, at: (f64, f64)) {
    let (ox, oy) = page.canvas_origin().await;
    let p = (ox + at.0, oy + at.1);
    page.browser.perform(json!([drag(p, p, 0)])).await;
}

/// Presses `button` of the mouse at `at`, in canvas pixels, and lifts it.
async fn press(page: &Page, at: (f64, f64), button: u8) {
    let (ox, oy) = page.canvas_origin().await;
    press_at(page, (ox + at.0, oy + at.1), button).await;
}

/// Presses `button` of the mouse at `at`, in viewport pixels, and lifts it.
async fn press_at(page: &Page, at: (f64, f64), button: u8) {
    page.browser
        .perform(json!([{ "type": "pointer", "id": "mouse",
        "parameters": { "pointerType": "mouse" }, "actions": [
            { "type": "pointerMove", "x": at.0 as i64, "y": at.1 as i64 },
            { "type": "pointerDown", "button": button },
            { "type": "pointerUp", "button": button },
        ]}]))
        .await;
}

/// The button of the mouse that opens a context menu.
const RIGHT: u8 = 2;

/// The centre of the canvas, in canvas pixels.
async fn canvas_centre(page: &Page) -> (f64, f64) {
    let size = page
        .browser
        .script(
            "const r = document.querySelector('canvas').getBoundingClientRect(); \
             return [r.width / 2, r.height / 2];",
            json!([]),
        )
        .await;
    (
        size[0].as_f64().expect("a width"),
        size[1].as_f64().expect("a height"),
    )
}

/// Presses with the mouse the entry `label` inside `region`, a selector.
async fn press_entry(page: &Page, region: &str, label: &str) {
    let at = page
        .browser
        .wait_for(
            &format!("{label} in {region}"),
            &format!(
                "const e = [...document.querySelectorAll({region:?} + ' :is(button, li)')].find(b => \
                   (b.textContent.trim().startsWith({label:?}) \
                     || b.getAttribute('aria-label')?.startsWith({label:?})) \
                   && b.checkVisibility()); \
                 if (!e) return null; \
                 e.scrollIntoView({{ block: 'nearest' }}); \
                 const r = e.getBoundingClientRect(); \
                 return [r.left + r.width / 2, r.top + r.height / 2];"
            ),
            STEP,
        )
        .await;
    let at = (
        at[0].as_f64().expect("an abscissa"),
        at[1].as_f64().expect("an ordinate"),
    );
    press_at(page, at, 0).await;
}

/// The context menu a right-click opens.
const MENU: &str = ".ambre-ctx-menu";

/// The context panel, beside the board.
const PANEL: &str = ".ambre-ctx-panel";

/// Selects nothing, with the select tool armed: `Escape` clears the
/// selection and reverts a creation tool to Select.
pub(crate) async fn deselect(page: &Page) {
    page.browser.perform(json!([key("\u{E00C}")])).await;
    page.wait_announced("Nothing selected").await;
}

/// `TOILE-UI-394`: the tool key and the drag are dispatched in one task, so
/// no frame runs between them. The drag still draws the rectangle. Driven
/// input cannot show this: the driver lets a frame pass between two ticks.
///
/// `TOILE-UI-465`: the `v` key and the click ride the same task, before the
/// Logic thread answers the creation. The click waits for the frame that
/// holds the rectangle, and selects it. A click sent by the driver after the
/// script raced that frame, and missed the rectangle now and then.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn a_tool_key_arms_the_press_that_follows_it() {
    let page = Page::new_document("toile").await;
    page.focus_canvas().await;
    page.browser
        .script_async(
            "const done = arguments[0]; const c = document.querySelector('canvas'); \
             const b = c.getBoundingClientRect(); \
             const at = (x, y) => ({ clientX: b.left + x, clientY: b.top + y, bubbles: true, \
               pointerId: 1, pointerType: 'mouse', isPrimary: true, button: 0, buttons: 1 }); \
             document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'r', code: 'KeyR', bubbles: true })); \
             document.activeElement.dispatchEvent(new KeyboardEvent('keyup', { key: 'r', code: 'KeyR', bubbles: true })); \
             c.dispatchEvent(new PointerEvent('pointerdown', at(300, 200))); \
             c.dispatchEvent(new PointerEvent('pointermove', at(360, 250))); \
             c.dispatchEvent(new PointerEvent('pointermove', at(420, 300))); \
             c.dispatchEvent(new PointerEvent('pointerup', { ...at(420, 300), buttons: 0 })); \
             document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'v', code: 'KeyV', bubbles: true })); \
             document.activeElement.dispatchEvent(new KeyboardEvent('keyup', { key: 'v', code: 'KeyV', bubbles: true })); \
             c.dispatchEvent(new PointerEvent('pointerdown', at(360, 250))); \
             c.dispatchEvent(new PointerEvent('pointerup', { ...at(360, 250), buttons: 0 })); \
             done(true);",
            json!([]),
        )
        .await;
    page.wait_announced("Rectangle").await;
}

/// `TOILE-UI-395`: `Zoom in` picked in the palette, then a click, with no
/// frame between them. The click lands where the zoom carried the
/// rectangle, so it selects it. A click read before the zoom misses it.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn a_palette_command_runs_before_the_click_that_follows_it() {
    let page = Page::new_document("toile").await;
    let size = page
        .browser
        .script(
            "const r = document.querySelector('canvas').getBoundingClientRect(); \
             return [r.width / 2, r.height / 2];",
            json!([]),
        )
        .await;
    let (cx, cy) = (
        size[0].as_f64().unwrap_or(0.0),
        size[1].as_f64().unwrap_or(0.0),
    );
    // A rectangle 300 pixels wide around the zoom's centre. A zoom of 1.2
    // carries its point at +140 to +168, past its edge at +150.
    draw_rect(&page, (cx - 150.0, cy - 60.0), (cx + 150.0, cy + 60.0)).await;
    deselect(&page).await;
    page.palette_row("Zoom in").await;
    // The modal holds the frame loop until its `close` event, so the
    // click sent from that event runs before any frame.
    page.browser
        .script_async(
            &format!(
                "const [x, y, done] = arguments; \
                 const c = document.querySelector('canvas'); \
                 const b = c.getBoundingClientRect(); \
                 const at = (buttons) => ({{ clientX: b.left + x, clientY: b.top + y, bubbles: true, \
                   pointerId: 1, pointerType: 'mouse', isPrimary: true, button: 0, buttons }}); \
                 document.querySelector('.ambre-palette-modal').addEventListener('close', () => {{ \
                   c.dispatchEvent(new PointerEvent('pointerdown', at(1))); \
                   c.dispatchEvent(new PointerEvent('pointerup', at(0))); \
                   done(true); \
                 }}, {{ once: true }}); \
                 {}.click();",
                palette_row_js("Zoom in")
            ),
            json!([cx + 168.0, cy]),
        )
        .await;
    page.wait_announced("Rectangle").await;
}

/// `TOILE-UI-256`: a drag with `Space` held pans, and once `Space` is up a
/// click on the rectangle, where the pan carried it, selects it.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn releasing_space_gives_the_board_back_to_its_tool() {
    let page = Page::new_document("toile").await;
    draw_rect(&page, (300.0, 200.0), (420.0, 300.0)).await;
    deselect(&page).await;
    let (ox, oy) = page.canvas_origin().await;

    page.browser
        .perform(json!([{ "type": "key", "id": "keyboard", "actions": [
            { "type": "keyDown", "value": "\u{E00D}" },
        ]}]))
        .await;
    page.browser
        .perform(json!([drag_still(
            (ox + 600.0, oy + 300.0),
            (ox + 700.0, oy + 350.0),
            8
        )]))
        .await;
    page.browser
        .perform(json!([{ "type": "key", "id": "keyboard", "actions": [
            { "type": "keyUp", "value": "\u{E00D}" },
        ]}]))
        .await;
    assert_eq!(
        page.announced().await,
        "Nothing selected",
        "the pan selected"
    );

    // The rectangle's centre was (360, 250); the pan moved it by (100, 50).
    click(&page, (460.0, 300.0)).await;
    page.wait_announced("Rectangle").await;
}

/// `TOILE-IO-085`: the SVG export of a board holding one rectangle lands in
/// the browser's download directory, as an SVG drawing that rectangle.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn an_svg_export_reaches_the_download_directory() {
    let page = Page::new_document("toile").await;
    draw_rect(&page, (300.0, 200.0), (420.0, 300.0)).await;
    page.command("Export as SVG").await;
    let (name, bytes) = page.download().await;
    let svg = String::from_utf8(bytes).expect("an SVG is text");
    assert!(name.ends_with(".svg"), "{name}");
    assert!(svg.starts_with("<svg"), "{svg}");
    assert_eq!(svg.matches("<rect").count(), 1, "{svg}");
}

/// One rectangle, as a file a user brings onto a board.
const ONE_RECT: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100\" height=\"60\">\
    <rect x=\"0\" y=\"0\" width=\"100\" height=\"60\" fill=\"#3a7\"/></svg>";

/// `TOILE-IO-020`: a file dropped on the board lands on it, and so does a
/// file chosen through the import picker.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn a_dropped_file_and_a_picked_file_both_land() {
    let page = Page::new_document("toile").await;
    page.drop_file(
        (300.0, 200.0),
        "one.svg",
        "image/svg+xml",
        ONE_RECT.as_bytes(),
    )
    .await;
    select_all_until(&page, "Rectangle").await;

    page.arm_picker().await;
    page.command("Import a file...").await;
    page.pick("two.svg", "image/svg+xml", ONE_RECT.as_bytes())
        .await;
    select_all_until(&page, "2 elements selected").await;
}

/// Selects everything until the board announces `text`: an import lands
/// a few frames after the file is read.
pub(crate) async fn select_all_until(page: &Page, text: &str) {
    let deadline = std::time::Instant::now() + STEP;
    loop {
        page.command("Select all").await;
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        let heard = page.announced().await;
        if heard == text {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the board said {heard:?}, not {text:?}"
        );
    }
}

/// Signs a second user in, in a second browser, and shares the board of
/// `first` with them. That browser has a profile of its own, so it holds
/// nothing of the board.
pub(crate) async fn invite_second(first: &Page) -> Page {
    let name = format!("belt-{}", uuid::Uuid::new_v4());
    let second = Page::home(first.relay()).await;
    second.sign_in(&name).await;
    first.share_with(&name).await;
    second
}

/// Opens the board of `first` on `second`, from the invite link `first`
/// copied.
pub(crate) async fn open_board_of(second: &Page, first: &Page) {
    let path = first.invite_link().await;
    second
        .browser
        .goto(&format!("{}{path}", second.origin))
        .await;
    second.wait_canvas().await;
}

/// A colour no part of the interface wears.
const MAGENTA: [u8; 3] = [255, 0, 255];

/// A square of one colour, as a PNG file a user brings onto a board.
fn square_png(rgb: [u8; 3]) -> Vec<u8> {
    let square = image::RgbImage::from_pixel(120, 120, image::Rgb(rgb));
    let mut png = std::io::Cursor::new(Vec::new());
    square
        .write_to(&mut png, image::ImageFormat::Png)
        .expect("a PNG");
    png.into_inner()
}

/// `SYNC-140`: an image one user drops reaches a second user's screen. The
/// first board shows the image once its upload is confirmed. The second
/// browser fetches the blob and opens it. The seal authenticates every
/// byte, so a byte either leg altered would leave the image unopened.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn an_image_crosses_the_object_store_whole() {
    let first = Page::new_document("toile").await;
    // The board is empty: the upload also waits for its creation (`SYNC-145`).
    first
        .drop_file((300.0, 200.0), "one.png", "image/png", &square_png(MAGENTA))
        .await;
    select_all_until(&first, "Image").await;

    let second = invite_second(&first).await;
    open_board_of(&second, &first).await;
    let deadline = std::time::Instant::now() + STEP;
    loop {
        let seen = second.color_at((300.0, 200.0)).await;
        if seen.iter().zip(MAGENTA).all(|(s, m)| s.abs_diff(m) <= 8) {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the second screen shows {seen:?} where the image is"
        );
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
}

/// `TOILE-336`, `TOILE-353`: a picture copied on a board pastes on another one
/// of the same page, whole and with no notice. It then pastes on a board that
/// a new load of the page opens, which keeps nothing but the clipboard, as
/// another tab does. Firefox takes no private type, so its other tab reads
/// none.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_copied_picture_pastes_on_another_board() {
    let page = Page::new_document("toile").await;
    page.browser.permit("clipboard-read").await;
    page.drop_file((300.0, 200.0), "one.png", "image/png", &square_png(MAGENTA))
        .await;
    select_all_until(&page, "Image").await;
    page.browser.script(RECORD_CLIPBOARD, json!([])).await;
    // A click, as `Page::focus_canvas` leaves the focus where no copy is heard.
    click(&page, (300.0, 200.0)).await;
    chord(&page, &["\u{e009}"], "c").await;
    // The copy is written once with its thumbnail. Chrome writes it again with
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
            json!([format!("/toile/{}", uuid::Uuid::now_v7())]),
        )
        .await;
    paste_picture(&page).await;
    if cfg!(feature = "firefox") {
        return;
    }
    page.open_new("toile").await;
    paste_picture(&page).await;
}

/// `TOILE-UI-521`, `TOILE-339`, `TOILE-330`: `Shift` adds a rectangle to the
/// selected one, and the two drop into a frame. The frame then holds them, so
/// a cut of the frame alone empties the board. One undo brings all back. The
/// way back of each: a second `Shift` press, and a drop outside.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn two_elements_dropped_in_a_frame_leave_with_it() {
    const SHIFT: &str = "\u{e008}";
    /// Where the frame lands, 300 screen pixels wide at the zoom of a new board.
    const FRAME: (f64, f64) = (100.0, 110.0);
    let page = Page::new_document("toile").await;
    draw_rect(&page, (520.0, 120.0), (580.0, 160.0)).await;
    // Far enough below that its floating bar leaves the first one clear.
    draw_rect(&page, (520.0, 340.0), (580.0, 380.0)).await;
    let shift = |way: &str| {
        json!([{ "type": "key", "id": "keyboard",
                 "actions": [{ "type": way, "value": SHIFT }] }])
    };
    // The same press takes the rectangle out, then adds it again.
    for selected in ["2 elements selected", "Rectangle", "2 elements selected"] {
        page.browser.perform(shift("keyDown")).await;
        click(&page, (550.0, 140.0)).await;
        page.browser.perform(shift("keyUp")).await;
        page.wait_announced(selected).await;
    }

    // No control of the page makes a frame, so a Miro export brings one.
    let frame = br##"{"type":"cursor-list","limit":50,"size":1,"total":1,"data":[
        {"id":"1","type":"frame","data":{"title":"Slide","format":"custom"},
         "style":{"fillColor":"#ffffff"},
         "position":{"x":0,"y":0,"origin":"center","relativeTo":"canvas_center"},
         "geometry":{"width":400,"height":400}}]}"##;
    page.drop_file(FRAME, "one.json", "application/json", frame)
        .await;
    let (ox, oy) = page.canvas_origin().await;
    let at = |x: f64, y: f64| (ox + x, oy + y);
    select_all_until(&page, "3 elements selected").await;
    deselect(&page).await;

    click(&page, (550.0, 360.0)).await;
    page.wait_announced("Rectangle").await;
    page.browser.perform(shift("keyDown")).await;
    click(&page, (550.0, 140.0)).await;
    page.browser.perform(shift("keyUp")).await;
    page.wait_announced("2 elements selected").await;
    page.browser
        .perform(json!([drag(at(550.0, 140.0), at(250.0, 140.0), 8)]))
        .await;
    deselect(&page).await;

    // The frame alone is selected, by a press on its empty part.
    click(&page, (130.0, 390.0)).await;
    page.wait_announced("Frame, Slide").await;
    chord(&page, &["\u{e009}"], "x").await;
    select_all_until(&page, "Nothing selected").await;
    chord(&page, &["\u{e009}"], "z").await;
    select_all_until(&page, "3 elements selected").await;

    // A duplicate and a copy of the frame alone each bring the two along.
    for key in ["d", "c"] {
        deselect(&page).await;
        click(&page, (130.0, 390.0)).await;
        page.wait_announced("Frame, Slide").await;
        chord(&page, &["\u{e009}"], key).await;
        if key == "c" {
            paste_until(&page, "6 elements selected").await;
        }
        select_all_until(&page, "6 elements selected").await;
        chord(&page, &["\u{e009}"], "z").await;
        select_all_until(&page, "3 elements selected").await;
    }

    // Dropped outside, the two leave the frame, and its cut leaves them.
    deselect(&page).await;
    click(&page, (250.0, 360.0)).await;
    page.wait_announced("Rectangle").await;
    page.browser.perform(shift("keyDown")).await;
    click(&page, (250.0, 140.0)).await;
    page.browser.perform(shift("keyUp")).await;
    page.wait_announced("2 elements selected").await;
    page.browser
        .perform(json!([drag(at(250.0, 140.0), at(550.0, 140.0), 8)]))
        .await;
    deselect(&page).await;
    click(&page, (130.0, 390.0)).await;
    page.wait_announced("Frame, Slide").await;
    chord(&page, &["\u{e009}"], "x").await;
    select_all_until(&page, "2 elements selected").await;
}

/// `CHROME-688`: three fields of the panel written in one turn of the page,
/// before the board answers the first, all reach the board. So a press on the
/// shape reads the three values back.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn panel_fields_written_in_one_turn_all_reach_the_board() {
    const FIELD: &str = "const field = n => [...document.querySelectorAll('.ambre-ctx-panel input')] \
         .find(i => i.getAttribute('aria-label') === n);";
    let page = Page::new_document("toile").await;
    draw_rect(&page, (300.0, 200.0), (400.0, 260.0)).await;
    deselect(&page).await;
    click(&page, (320.0, 220.0)).await;
    page.wait_announced("Rectangle").await;
    let shown = format!("{FIELD} return !!field('Width');");
    page.browser
        .wait_for("the width of the shape", &shown, STEP)
        .await;
    page.browser
        .script(
            &format!(
                "{FIELD} for (const [n, v] of [['Width', '170'], ['Height', '130'], ['Corners', '3']]) {{ \
                   const i = field(n); i.focus(); i.value = v; \
                   i.dispatchEvent(new Event('change', {{ bubbles: true }})); }}"
            ),
            json!([]),
        )
        .await;
    // The last field holds the keys until it gives them back.
    page.browser
        .script("document.activeElement.blur();", json!([]))
        .await;
    page.focus_canvas().await;
    let deadline = std::time::Instant::now() + STEP;
    loop {
        // A new selection reads the board, and no draft of a field.
        deselect(&page).await;
        click(&page, (320.0, 220.0)).await;
        page.wait_announced("Rectangle").await;
        let read = page
            .browser
            .script(
                &format!(
                    "{FIELD} return ['Width', 'Height', 'Corners'].map(n => field(n)?.value);"
                ),
                json!([]),
            )
            .await;
        if read == json!(["170", "130", "3"]) {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the panel reads {read}"
        );
    }
}

/// `TOILE-UI-540`: a press on a swatch, then at once a press on another
/// rectangle. The first takes the colour, and the second stays as it was.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_colour_stays_on_the_shape_selected_at_the_press() {
    /// The swatch of the panel the script reads.
    const SWATCH: &str = "const s = document.querySelector('.toile-swatches .ambre-swatch');";
    let page = Page::new_document("toile").await;
    draw_rect(&page, (120.0, 160.0), (220.0, 220.0)).await;
    draw_rect(&page, (120.0, 340.0), (220.0, 400.0)).await;
    let pressed = format!("{SWATCH} return s && s.getAttribute('aria-pressed');");
    deselect(&page).await;
    click(&page, (140.0, 180.0)).await;
    page.wait_announced("Rectangle").await;
    let at = page
        .browser
        .wait_for(
            "a swatch",
            &format!(
                "{SWATCH} if (!s) return null; const r = s.getBoundingClientRect(); \
                 return [r.x + r.width / 2, r.y + r.height / 2];"
            ),
            STEP,
        )
        .await;
    let coord = |i: usize| at[i].as_f64().expect("a coordinate");
    let (ox, oy) = page.canvas_origin().await;
    // One sequence, so no answer of the driver comes between the two.
    let mut presses = drag((coord(0), coord(1)), (coord(0), coord(1)), 0);
    let mut next = drag((ox + 140.0, oy + 360.0), (ox + 140.0, oy + 360.0), 0);
    let more = next["actions"].as_array_mut().expect("the second press");
    presses["actions"]
        .as_array_mut()
        .expect("the first press")
        .append(more);
    page.browser.perform(json!([presses])).await;
    for (y, wanted) in [(360.0, "false"), (180.0, "true")] {
        let deadline = std::time::Instant::now() + STEP;
        loop {
            deselect(&page).await;
            click(&page, (140.0, y)).await;
            page.wait_announced("Rectangle").await;
            let read = page.browser.script(&pressed, json!([])).await;
            if read == json!(wanted) {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "{y}: {read}");
        }
    }
}

/// Pastes until the board says `text` once all is selected. The page writes
/// the clipboard after the copy, and a paste before that lands nothing.
async fn paste_until(page: &Page, text: &str) {
    let deadline = std::time::Instant::now() + STEP;
    loop {
        deselect(page).await;
        chord(page, &["\u{e009}"], "v").await;
        page.command("Select all").await;
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        if page.announced().await == text {
            return;
        }
        assert!(std::time::Instant::now() < deadline, "no paste landed");
    }
}

/// Whether the screen shows the picture of the test.
async fn shows_magenta(page: &Page) -> bool {
    let near = |p: &image::Rgb<u8>| p.0.iter().zip(MAGENTA).all(|(s, m)| s.abs_diff(m) <= 8);
    page.canvas_shot()
        .await
        .pixels()
        .filter(|p| near(p))
        .count()
        > 1000
}

/// Pastes on the empty board of the page until the picture lands with its
/// file. Nothing on a Firefox page tells when the file of the copy came. A
/// paste before it lands a thumbnail with a notice, so Firefox takes it back
/// and pastes again.
async fn paste_picture(page: &Page) {
    page.wait_canvas().await;
    let deadline = std::time::Instant::now() + STEP;
    while shows_magenta(page).await {
        assert!(std::time::Instant::now() < deadline, "the old board stays");
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
    let deadline = std::time::Instant::now() + 3 * STEP;
    loop {
        click(page, (60.0, 300.0)).await;
        chord(page, &["\u{e009}"], "v").await;
        while !shows_magenta(page).await {
            assert!(
                std::time::Instant::now() < deadline,
                "no picture was pasted"
            );
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        }
        let told = page
            .browser
            .script(
                "return [...document.querySelectorAll('[role=status]')] \
                   .map(e => e.textContent).filter(t => t.includes('it again'));",
                json!([]),
            )
            .await;
        if told == json!([]) {
            return;
        }
        assert!(
            cfg!(feature = "firefox") && std::time::Instant::now() < deadline,
            "the picture kept its thumbnail: {told}"
        );
        chord(page, &["\u{e009}"], "z").await;
        page.browser
            .wait_for(
                "the notice to leave",
                "return ![...document.querySelectorAll('[role=status]')] \
                   .some(e => e.textContent.includes('it again'));",
                STEP,
            )
            .await;
    }
}

/// `TOILE-044`: an arrow one peer draws between two shapes while another
/// deletes one of them is announced on both, once each has both edits.
/// The two peers are two users in two browsers. The second one's Sync
/// worker is paused while it draws, so the two edits cross.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
#[cfg_attr(
    feature = "firefox",
    ignore = "pauses a worker through the DevTools Protocol, which Firefox does not speak"
)]
async fn an_arrow_a_peer_strands_is_announced_on_both() {
    let first = Page::new_document("toile").await;
    draw_rect(&first, (300.0, 200.0), (360.0, 260.0)).await;
    draw_rect(&first, (500.0, 200.0), (560.0, 260.0)).await;
    deselect(&first).await;
    let second = invite_second(&first).await;
    open_board_of(&second, &first).await;
    select_all_until(&second, "2 elements selected").await;
    deselect(&second).await;
    let sync = second.worker("ambre-sync").await;
    let paused = second.pause_worker(&sync).await;

    let (ox, oy) = second.canvas_origin().await;
    second.focus_canvas().await;
    // The arrow takes `A`, the letter of the mockup (`CHROME-292`).
    second.browser.perform(json!([key("a")])).await;
    second
        .browser
        .wait_for(
            "the connector tool",
            "return document.getElementById('ambre-canvas').style.cursor === 'crosshair';",
            STEP,
        )
        .await;
    second
        .browser
        .perform(json!([drag(
            (ox + 330.0, oy + 230.0),
            (ox + 530.0, oy + 230.0),
            8
        )]))
        .await;

    click(&first, (530.0, 230.0)).await;
    first.wait_announced("Rectangle").await;
    first.browser.perform(json!([key("\u{E017}")])).await;
    first.wait_announced("Nothing selected").await;

    second.resume_worker(paused).await;
    // A toast stays a few seconds: both are watched at once.
    tokio::join!(
        second.wait_toast("An arrow lost an end"),
        first.wait_toast("An arrow lost an end"),
    );
}

/// `KINETIC-011`: a marquee the browser cancels mid-drag ends as a release
/// where the pointer last was, so it selects what it covered.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn a_cancelled_mouse_drag_ends_where_the_pointer_was() {
    let page = Page::new_document("toile").await;
    draw_rect(&page, (300.0, 200.0), (360.0, 260.0)).await;
    draw_rect(&page, (400.0, 200.0), (460.0, 260.0)).await;
    deselect(&page).await;
    let (ox, oy) = page.canvas_origin().await;

    let mut moves = vec![
        json!({ "type": "pointerMove", "x": (ox + 250.0) as i64, "y": (oy + 150.0) as i64 }),
        json!({ "type": "pointerDown", "button": 0 }),
    ];
    for i in 1..=8 {
        let t = f64::from(i) / 8.0;
        moves.push(json!({
            "type": "pointerMove", "duration": 16,
            "x": (ox + 250.0 + 250.0 * t) as i64, "y": (oy + 150.0 + 160.0 * t) as i64,
        }));
    }
    page.browser
        .perform(json!([{ "type": "pointer", "id": "mouse",
            "parameters": { "pointerType": "mouse" }, "actions": moves }]))
        .await;
    // The button is still down: the browser takes the gesture over.
    page.browser
        .script(
            "document.querySelector('canvas').dispatchEvent(new PointerEvent('pointercancel', \
               { bubbles: true, pointerId: 1, pointerType: 'mouse', isPrimary: true }));",
            json!([]),
        )
        .await;
    page.wait_announced("2 elements selected").await;
}

/// `TOILE-UI-422`, `CHROME-027`: with a rectangle selected, `Shift+F10`
/// opens the board's menu with the focus on its first entry. Four
/// presses of the down arrow reach Delete, and Enter runs it: the
/// rectangle leaves the screen, and the focus returns to the board.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build and chromedriver; run just test-browser"
)]
async fn the_menu_key_opens_the_board_menu_and_runs_an_entry() {
    const SHIFT: &str = "\u{E008}";
    const F10: &str = "\u{E03A}";
    const DOWN: &str = "\u{E015}";
    const ENTER: &str = "\u{E007}";
    let page = Page::new_document("toile").await;
    let (a, b) = ((300.0, 200.0), (420.0, 300.0));
    let edge = top_edge(a, b);
    draw_rect(&page, a, b).await;

    page.browser
        .perform(json!([{ "type": "key", "id": "keyboard", "actions": [
            { "type": "keyDown", "value": SHIFT },
            { "type": "keyDown", "value": F10 },
            { "type": "keyUp", "value": F10 },
            { "type": "keyUp", "value": SHIFT },
        ]}]))
        .await;
    page.browser
        .wait_for(
            "the focus on the first entry of the menu",
            "const a = document.activeElement; \
             return !!a && !!a.closest('.ambre-ctx-menu') && a.textContent.includes('Cut');",
            STEP,
        )
        .await;
    for _ in 0..4 {
        page.browser.perform(json!([key(DOWN)])).await;
    }
    page.browser
        .wait_for(
            "the focus on Delete",
            "const a = document.activeElement; \
             return !!a && !!a.closest('.ambre-ctx-menu') && a.textContent.includes('Delete');",
            STEP,
        )
        .await;
    page.browser.perform(json!([key(ENTER)])).await;

    page.browser
        .wait_for(
            "the menu closed, and the focus back on the board",
            "const a = document.activeElement; \
             return !document.querySelector('.ambre-ctx-menu') && !!a \
               && a !== document.body && !a.closest('.ambre-ctx-menu');",
            STEP,
        )
        .await;
    let deadline = std::time::Instant::now() + STEP;
    loop {
        let seen = edge_colors(&page, edge).await;
        if !shows_shape(&seen) {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the board still shows {seen:?} where the deleted rectangle was"
        );
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}

/// `TOILE-UI-528`: a press with the text tool and the letters right behind
/// it write one text, though its editor opens a few frames later.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn the_letters_behind_a_new_text_of_a_board_all_land() {
    let page = Page::new_document("toile").await;
    page.focus_canvas().await;
    page.browser.perform(json!([key("t")])).await;
    // `r` and `a` arm a tool when no text waits for them.
    page.press_and_type((400.0, 300.0), "rapid art").await;
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    page.browser.perform(json!([key("\u{E00C}")])).await;
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    page.command("Export as SVG").await;
    let (_, bytes) = page.download().await;
    let svg = String::from_utf8(bytes).expect("an SVG is text");
    assert!(svg.contains(">rapid art</text>"), "{svg}");

    // The text is still selected, so each letter is text again, the ones of
    // the tools too (`TOILE-UI-060`).
    page.type_keys("north road").await;
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    page.browser.perform(json!([key("\u{E00C}")])).await;
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    page.command("Export as SVG").await;
    let (_, bytes) = page.download().await;
    let svg = String::from_utf8(bytes).expect("an SVG is text");
    assert!(svg.contains(">north road</text>"), "{svg}");
}

/// The paste of another application on a bare board.
#[path = "toile_paste_tests.rs"]
mod paste;

/// A locked element, and its way back.
#[path = "toile_locked_tests.rs"]
mod locked;

/// A deck started from an empty board.
#[path = "toile_slides_tests.rs"]
mod slides;

/// The arrow tool.
#[path = "toile_arrows_tests.rs"]
mod arrows;

/// The shape tool.
#[path = "toile_shapes_tests.rs"]
mod shapes;

/// The link, the reaction and the corrected comment of a board.
#[path = "toile_marks_tests.rs"]
mod marks;

/// The combinations of several shapes.
#[path = "toile_combine_tests.rs"]
mod combine;

/// A frame that lays out its content.
#[path = "toile_layout_tests.rs"]
mod layout;

/// A chart of the board, from the Insert menu to its picture.
#[path = "toile_charts_tests.rs"]
mod charts;
