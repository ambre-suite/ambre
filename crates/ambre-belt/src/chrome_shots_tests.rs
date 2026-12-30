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
const ENTER: &str = "\u{E007}";
const ESCAPE: &str = "\u{E00C}";
const END: &str = "\u{E010}";
const HOME: &str = "\u{E011}";
const RIGHT: &str = "\u{E014}";
const DOWN: &str = "\u{E015}";
const PAGE_DOWN: &str = "\u{E00F}";

/// The three applications, in the order the shots take them, and the
/// name the mockup gives the document of each.
const DOCS: [(&str, &str); 3] = [
    ("prose", "Letter to members"),
    ("trame", "Budget 2027"),
    ("toile", "Customer journey workshop"),
];

/// The first page of the Prose letter: the page the mockup draws.
const LETTER: &str = "## Meeting of 12 December\n\n\
    Dear members, the autumn workshop showed that several people can write one document \
    without ever waiting for anyone. Each keeps their own copy, and convergence without a \
    server reconciles the changes as soon as the machines meet again.\n\n\
    We propose three topics for the session: next year's budget, the workshop calendar and \
    the welcome of new members.\n\n\
    The minutes will be shared in Ambre the same evening. You can comment on them right in \
    the margin, with no attachment and no message thread.\n\n\
    The committee\n";

/// The second page of the letter. The mockup counts it and does not draw
/// it: its status bar reads 312 words, 1,840 characters and page 1 of 2. The two pages hold 312 words and 1,840 characters with the spaces.
const LETTER_NEXT: &str = "## Practical details\n\n\
    The session opens at seven in the spacious hall of the community centre. Doors open \
    from half past six, and tea and coffee will be served at the entrance while members \
    arrive.\n\n\
    Budget. The treasurer presents the accounts of the year and the draft budget for 2027. \
    Rent stays the largest item, and the workshops grow with the number of participants. \
    Each member receives the sheet a week before the meeting, so questions can be prepared \
    unhurriedly at home.\n\n\
    Calendar. The workshops return every second Saturday of the month, from January to \
    June. Two evening sessions are added in spring for members who work at weekends. \
    Volunteers can register for a date directly in the shared calendar.\n\n\
    Welcome. New members receive a comprehensive guide and an invitation to the documents \
    of the association. A mentor stays in touch during the first three months and answers \
    practical questions.\n\n\
    Members who cannot attend may give a proxy to another member. Please send it to the \
    secretary before Friday, so that the votes can be counted fairly.\n\n\
    After the votes, the evening continues with a shared meal. Everyone is welcome to bring \
    a plate, a drink or a dessert to share. The kitchen stays open until eleven, and \
    volunteers will clean the room together before closing the doors of the centre for the \
    night.\n";

/// The paragraphs of the first page, then of the whole letter, as the
/// status bar counts them once each import has landed.
const LETTER_PARAGRAPHS: [&str; 2] = ["5 paragraphs", "12 paragraphs"];

/// The figures of the letter the status bar reads once it is whole, the
/// caret on the first of its two pages.
const LETTER_FIGURES: [&str; 2] = ["312 words", "page 1 of 2"];

/// The tabs of the mockup's workbook, in their order. The first is the
/// sheet the mockup draws.
const SHEETS: [&str; 3] = ["Expenses", "Income", "Summary"];

/// The rows of each sheet of the workbook, the header first. A number
/// shows with a thousands separator and no decimal, as the mockup shows
/// `2,400`. The first and the last row of a sheet are bold, and the heads
/// of the figures sit to the right.
const BUDGET: [&[&[&str]]; 3] = [
    &[
        &["Item", "Q1", "Q2", "Q3", "Q4", "Total"],
        &["Rent", "2400", "2400", "2400", "2400", "9600"],
        &["Energy", "610", "380", "290", "720", "2000"],
        &["Equipment", "1150", "300", "0", "900", "2350"],
        &["Workshops", "800", "1200", "650", "1400", "4050"],
        &["Communication", "240", "180", "300", "240", "960"],
        &["Total", "5200", "4460", "3640", "5660", "18960"],
    ],
    &[
        &["Item", "Q1", "Q2", "Q3", "Q4", "Total"],
        &["Membership fees", "3200", "800", "400", "1600", "6000"],
        &["Workshop fees", "1400", "2100", "1200", "2500", "7200"],
        &["Grants", "0", "2500", "0", "2500", "5000"],
        &["Donations", "300", "150", "200", "650", "1300"],
        &["Total", "4900", "5550", "1800", "7250", "19500"],
    ],
    &[
        &["Item", "Amount"],
        &["Income", "19500"],
        &["Expenses", "18960"],
        &["Balance", "540"],
    ],
];

/// The number format of every number of the workbook.
const THOUSANDS: &str = "#,##0";

/// The media type of an Excel workbook.
const XLSX: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";

/// The zoom of the mockup's board, as the zoom menu of the app names it.
const BOARD_ZOOM: &str = "75%";

/// The scale of the mockup's board: its zoom of 75 %.
const BOARD_SCALE: f64 = 0.75;

/// One item of the mockup's board: its top-left corner and its size,
/// both on the board, as `toileCanvas` of the mockup writes them.
struct Item {
    corner: (f64, f64),
    size: (f64, f64),
}

impl Item {
    /// The centre of the item, on the board.
    fn centre(&self) -> (f64, f64) {
        (
            self.corner.0 + self.size.0 / 2.0,
            self.corner.1 + self.size.1 / 2.0,
        )
    }

    /// A point inside the item, under its label, on the board.
    fn inside(&self) -> (f64, f64) {
        let (x, y) = self.centre();
        (x, y + self.size.1 * 0.3)
    }
}

/// The rectangle `Discovery`, which the `selection` state selects.
const DISCOVERY: Item = Item {
    corner: (240.0, 120.0),
    size: (220.0, 120.0),
};

/// The sticky note of the mockup, turned by 2 degrees.
const NOTE: Item = Item {
    corner: (10.0, 300.0),
    size: (170.0, 130.0),
};

/// The ellipse `First trial`, which the arrow from `Discovery` reaches.
const FIRST_TRIAL: Item = Item {
    corner: (600.0, 30.0),
    size: (170.0, 110.0),
};

/// The green rectangle `Retention`.
const RETENTION: Item = Item {
    corner: (560.0, 260.0),
    size: (200.0, 100.0),
};

/// Where a board opens its origin, from the top-left corner of a wide
/// canvas and of a narrow one. The viewport spec of Toile states both
/// points in section 2, and the mockup draws its board from them.
const OPEN_INSET: (f64, f64) = (60.0, 50.0);
const OPEN_INSET_COMPACT: (f64, f64) = (-40.0, 40.0);

/// The width under which a canvas is narrow, as the viewport spec of
/// Toile states it.
const COMPACT_WIDTH: f64 = 600.0;

/// Where the board as it opens shows its point `at`, in canvas pixels.
/// The board opens at the zoom of the mockup, so each device draws the
/// board where the mockup draws it.
async fn on_screen(page: &Page, at: (f64, f64)) -> (f64, f64) {
    let width = page
        .browser
        .script(
            "return document.querySelector('canvas').getBoundingClientRect().width;",
            json!([]),
        )
        .await
        .as_f64()
        .unwrap_or(0.0);
    let inset = if width < COMPACT_WIDTH {
        OPEN_INSET_COMPACT
    } else {
        OPEN_INSET
    };
    (inset.0 + at.0 * BOARD_SCALE, inset.1 + at.1 * BOARD_SCALE)
}

/// The display names of one seed. The dev sign-in derives the keys from
/// the name, and the avatar its initials (`PROFILE-002`).
pub(crate) struct Names {
    pub(crate) me: String,
    pub(crate) bruno: String,
    pub(crate) chloe: String,
}

impl Names {
    /// The names whose initials the mockup draws: `AM`, `BR` and `CH`.
    /// They are the same on every run, so a run needs a database of its
    /// own. The home screen would list the documents of each run.
    pub(crate) fn mockup() -> Self {
        Self {
            me: "Alice Martin".to_owned(),
            bruno: "Bruno".to_owned(),
            chloe: "Chlo\u{e9}".to_owned(),
        }
    }

    /// The same initials, each name with a fresh second word, so a run on
    /// a shared database meets no account of an earlier run.
    pub(crate) fn fresh() -> Self {
        let tag = uuid::Uuid::new_v4().simple().to_string();
        let tag = &tag[..6];
        Self {
            me: format!("Alice M{tag}"),
            bruno: format!("Bruno R{tag}"),
            chloe: format!("Chlo\u{e9} H{tag}"),
        }
    }
}

/// The three members of one seed, each in a browser of their own.
pub(crate) struct Cast {
    pub(crate) names: Names,
    pub(crate) me: Page,
    pub(crate) bruno: Page,
    pub(crate) chloe: Page,
}

/// One seeded document: its kind, its address for the user and the
/// invite path of the two peers.
pub(crate) struct Doc {
    pub(crate) kind: &'static str,
    pub(crate) url: String,
    pub(crate) invite: String,
}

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

/// Clicks the element `sel` names with the pointer, at its centre, once
/// it shows. A script `click()` leaves the page with no pointer press.
/// The browser then lights the focus of the menu as a keyboard focus
/// (`CHROME-373`). Answers whether the element showed.
async fn click_el(page: &Page, sel: &str) -> bool {
    let sel = Value::String(sel.to_owned());
    let deadline = Instant::now() + STEP;
    loop {
        let at = page
            .browser
            .script(
                &format!(
                    "const b = document.querySelector({sel}); \
                     if (!b || !b.checkVisibility()) return null; \
                     const r = b.getBoundingClientRect(); \
                     return [r.left + r.width / 2, r.top + r.height / 2];"
                ),
                json!([]),
            )
            .await;
        if let (Some(x), Some(y)) = (at[0].as_f64(), at[1].as_f64()) {
            page.browser.perform(json!([drag((x, y), (x, y), 0)])).await;
            tokio::time::sleep(Duration::from_millis(200)).await;
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
}

/// Clicks the canvas at `at`, in canvas pixels.
async fn click_canvas(page: &Page, at: (f64, f64)) {
    let (ox, oy) = page.canvas_origin().await;
    // A phone window is narrower than the point a desktop pass aims at:
    // the click stays inside the window, or WebDriver refuses the move.
    let view = page
        .browser
        .script("return [innerWidth, innerHeight];", json!([]))
        .await;
    let edge = |i: usize| view[i].as_f64().unwrap_or(f64::MAX) - 2.0;
    let p = (
        (ox + at.0).clamp(1.0, edge(0)),
        (oy + at.1).clamp(1.0, edge(1)),
    );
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

/// The selection of each application, set or cleared. `words` counts the
/// word moves to the Prose target.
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
        // A press on the ground beside the page leaves nothing in focus,
        // as the mockup's margin click does. The page fits the window,
        // so the ground is the left edge of the canvas.
        ("prose", false) => {
            click_canvas(page, (300.0, 200.0)).await;
            click_canvas(page, (3.0, 200.0)).await;
        }
        ("trame", _) => {
            // The grid scrolls back to its origin first. A pass on a
            // narrower device leaves it scrolled, and the click would
            // land on another cell (`CHROME-395`).
            page.focus_canvas().await;
            chord(page, &[CONTROL], HOME).await;
            tokio::time::sleep(Duration::from_millis(300)).await;
            // B2, the cell the mockup's cursor sits on.
            click_canvas(page, (170.0, 54.0)).await;
            if selected {
                for k in [RIGHT, RIGHT, DOWN, DOWN, DOWN] {
                    chord(page, &[SHIFT], k).await;
                }
            }
        }
        ("toile", true) => {
            // Above its label, which covers the centre of the shape.
            let (x, y) = DISCOVERY.centre();
            let at = on_screen(page, (x, y - DISCOVERY.size.1 / 4.0)).await;
            click_canvas(page, at).await;
        }
        ("toile", false) => {
            page.focus_canvas().await;
            press(page, &[ESCAPE]).await;
        }
        _ => panic!("no application {kind}"),
    }
    tokio::time::sleep(Duration::from_millis(400)).await;
}

/// Polls until the status bar reads `figure`, such as `page 1 of 2`. Answers
/// whether it did.
async fn counted(page: &Page, figure: &str) -> bool {
    let figure = Value::String(figure.to_owned());
    until(
        page,
        &format!(
            "return [...document.querySelectorAll('.ambre-statusbar .stat')] \
               .some(s => s.textContent === {figure});"
        ),
        STEP,
    )
    .await
}

/// The names of the sheet tabs, in their order.
async fn tabs(page: &Page) -> Vec<String> {
    page.browser
        .script(
            "return [...document.querySelectorAll('.statusbar-tabs .tab')] \
               .map(t => t.textContent);",
            json!([]),
        )
        .await
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| t.as_str().map(str::to_owned))
        .collect()
}

/// The text of each toast on `page`, for the message of a failed seed.
async fn toasts(page: &Page) -> Value {
    page.browser
        .script(
            "return [...document.querySelectorAll('.ambre-toast')].map(t => t.textContent);",
            json!([]),
        )
        .await
}

/// Starts the relay and signs the three members in, each in a browser of
/// their own. `database` names the database of the relay, when the run
/// has one of its own.
pub(crate) async fn cast(names: Names, database: Option<String>) -> Cast {
    let env: Vec<(&str, String)> = database
        .map(|url| ("DATABASE_URL", url))
        .into_iter()
        .collect();
    let relay = Arc::new(Relay::start_with(&env).await);
    let (me, bruno, chloe) = tokio::join!(
        member(Arc::clone(&relay), &names.me),
        member(Arc::clone(&relay), &names.bruno),
        member(relay, &names.chloe),
    );
    Cast {
        names,
        me,
        bruno,
        chloe,
    }
}

/// A page of `relay`, signed in as `name`.
async fn member(relay: Arc<Relay>, name: &str) -> Page {
    let page = Page::home(relay).await;
    page.sign_in(name).await;
    page
}

/// Invites `name` to the open document through the share dialog, and
/// answers the invite path the dialog shows. The first invite of a member
/// confirms the first sight of their key, and a later one finds it known.
async fn invite(page: &Page, name: &str) -> String {
    let name = Value::String(name.to_owned());
    page.browser
        .wait_for(
            "the share dialog",
            &format!(
                "const i = document.querySelector('.ambre-share-input'); \
                 if (!i || !i.checkVisibility()) {{ \
                   document.querySelector('.ambre-header-end .ambre-primary-button').click(); \
                   return false; }} \
                 i.value = {name}; \
                 i.dispatchEvent(new Event('input', {{ bubbles: true }})); \
                 document.querySelector('.ambre-share-invite').requestSubmit(); \
                 return true;"
            ),
            STEP,
        )
        .await;
    let path = page
        .browser
        .wait_for(
            &format!("{name} among the members"),
            &format!(
                "const k = document.querySelector('.ambre-tofu-confirm'); \
                 if (k) {{ k.click(); return false; }} \
                 if (![...document.querySelectorAll('.ambre-share-member-name')] \
                   .some(e => e.textContent.includes({name}))) return false; \
                 const l = document.querySelector('.ambre-share-link-input'); \
                 if (!l || !l.value) return false; \
                 const u = new URL(l.value); \
                 document.querySelector('.ambre-share-panel .ambre-dialog-actions button').click(); \
                 return u.pathname + u.hash;"
            ),
            STEP,
        )
        .await;
    path.as_str().expect("the invite path").to_owned()
}

/// Gives the document of `kind` the name the mockup gives it. The user
/// renames its card on the home screen, right after leaving the document. Answers once the card shows the name the rename sent.
async fn rename(page: &Page, kind: &str) {
    let name = DOCS
        .iter()
        .find(|(k, _)| *k == kind)
        .map(|(_, name)| *name)
        .expect("a name for each kind");
    page.browser.goto(&format!("{}/", page.origin)).await;
    let (kind, name) = (
        Value::String(kind.to_owned()),
        Value::String(name.to_owned()),
    );
    page.browser
        .wait_for(
            &format!("the {kind} card named {name}"),
            &format!(
                "const card = [...document.querySelectorAll('.ambre-home-row')] \
                   .find(c => c.querySelector('.ambre-home-tile').dataset.kind === {kind}); \
                 if (!card) return false; \
                 const shown = card.querySelector('.ambre-home-name'); \
                 if (shown && shown.textContent === {name}) return true; \
                 const input = card.querySelector('.ambre-home-rename-field'); \
                 if (!input) {{ \
                   const item = document.querySelector('.ambre-home-rowmenu .ambre-home-rename'); \
                   if (item) item.click(); else card.querySelector('.ambre-home-more').click(); \
                   return false; \
                 }} \
                 input.value = {name}; \
                 input.dispatchEvent(new Event('input', {{ bubbles: true }})); \
                 input.dispatchEvent(new KeyboardEvent('keydown', {{ key: 'Enter', bubbles: true }})); \
                 return false;"
            ),
            STEP,
        )
        .await;
}

/// Writes the letter in two imports, with a page break between its two
/// pages. The break lands after the block the slash menu opens in. So
/// the slash goes at the start of the closing line of the first page. A
/// second import lands after the last block.
async fn seed_prose(page: &Page) {
    let md = "text/markdown";
    import(
        page,
        "Import a Markdown file",
        "letter.md",
        md,
        LETTER.as_bytes(),
    )
    .await;
    counted(page, LETTER_PARAGRAPHS[0]).await;
    click_canvas(page, (300.0, 200.0)).await;
    chord(page, &[CONTROL], END).await;
    press(page, &[HOME, "/", "p", "a", "g", "e"]).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    press(page, &[ENTER]).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    import(
        page,
        "Import a Markdown file",
        "details.md",
        md,
        LETTER_NEXT.as_bytes(),
    )
    .await;
    counted(page, LETTER_PARAGRAPHS[1]).await;
}

/// The workbook of the mockup as an Excel file: three sheets, each number
/// under the thousands format, the first and the last row bold.
fn workbook() -> Vec<u8> {
    use ambre_core::Validated;
    use ambre_core::index::Pos;
    use ambre_xlsx::cellref::CellRef;
    use ambre_xlsx::model::{Cell, CellStyle, Content, NumberFormat, Sheet, StyleId};

    let format = NumberFormat::Custom(Validated::parse(THOUSANDS).expect("a number format"));
    let bold = ambre_core::Weight::Bold;
    let styles = vec![
        CellStyle::default(),
        CellStyle {
            format: format.clone(),
            ..CellStyle::default()
        },
        CellStyle {
            weight: bold,
            ..CellStyle::default()
        },
        CellStyle {
            weight: bold,
            format,
            ..CellStyle::default()
        },
        // The heads of the figures, which the mockup sets to the right
        // over their column (`td.n`).
        CellStyle {
            weight: bold,
            h_align: ambre_xlsx::model::HAlign::Right,
            ..CellStyle::default()
        },
    ];
    let sheets = SHEETS
        .iter()
        .zip(BUDGET)
        .map(|(name, rows)| {
            let mut sheet = Sheet::named(Validated::parse(*name).expect("a sheet name"));
            for (r, row) in rows.iter().enumerate() {
                let strong = if r == 0 || r + 1 == rows.len() { 2 } else { 0 };
                for (c, text) in row.iter().enumerate() {
                    let at = CellRef::new(Pos::from_usize(r), Pos::from_usize(c))
                        .expect("a cell of the sheet");
                    let (value, numeric) = match text.parse::<f64>() {
                        Ok(n) => (ambre_xlsx::model::Value::Number(n), 1),
                        Err(_) => (ambre_xlsx::model::Value::Text((*text).to_owned()), 0),
                    };
                    let style = if r == 0 && c > 0 { 4 } else { strong + numeric };
                    sheet.cells.push(Cell {
                        at,
                        content: Content::Value(value),
                        style: StyleId::at(Pos::from_usize(style)),
                    });
                }
            }
            sheet
        })
        .collect();
    let book = ambre_xlsx::Workbook {
        sheets,
        styles,
        media: ambre_core::index::IdxVec::new(),
    };
    ambre_xlsx::write(&book)
        .expect("the workbook writes")
        .bytes
        .into_bytes()
}

/// Imports the workbook, then deletes the default sheet the import adds
/// its sheets beside, through the menu of its tab, and shows the first
/// sheet.
async fn seed_trame(page: &Page) {
    import(
        page,
        "Import Excel workbook",
        "budget-2027.xlsx",
        XLSX,
        &workbook(),
    )
    .await;
    let keep = json!(SHEETS);
    let landed = until(
        page,
        &format!(
            "const keep = {keep}; \
             const tabs = [...document.querySelectorAll('.statusbar-tabs .tab')]; \
             if (!keep.every(k => tabs.some(t => t.textContent === k))) return false; \
             const extra = tabs.find(t => !keep.includes(t.textContent)); \
             if (!extra) return true; \
             const item = [...document.querySelectorAll('.ambre-tab-menu button')] \
               .find(b => b.textContent === 'Delete'); \
             if (item) {{ item.click(); return false; }} \
             const r = extra.getBoundingClientRect(); \
             extra.dispatchEvent(new MouseEvent('contextmenu', {{ bubbles: true, \
               cancelable: true, clientX: r.left + 4, clientY: r.top + 4 }})); \
             return false;"
        ),
        STEP,
    )
    .await;
    if !landed {
        panic!(
            "the Trame seed holds the tabs {:?}, and the page says {}",
            tabs(page).await,
            toasts(page).await
        );
    }
    let shown = until(
        page,
        "const t = [...document.querySelectorAll('.statusbar-tabs .tab')] \
           .find(t => t.textContent === 'Expenses'); \
         if (!t) return false; t.click(); return t.classList.contains('active');",
        STEP,
    )
    .await;
    assert!(shown, "the Trame seed shows its first sheet");
}

/// A shape of the mockup's board that the user draws by hand. It names its
/// place, the key of its tool and its kind as the board names it. It also
/// names its fill swatch, its fill and its stroke.
struct Drawn {
    item: &'static Item,
    tool: &'static str,
    kind: &'static str,
    swatch: &'static str,
    fill: &'static str,
    stroke: &'static str,
}

/// The two shapes the user draws after `Discovery`: `First trial` and
/// `Retention`. A drawing dropped on the board lands as a path, which holds
/// no label, so the user draws each with its tool.
const DRAWN: [Drawn; 2] = [
    Drawn {
        item: &FIRST_TRIAL,
        tool: "o",
        kind: "Ellipse",
        swatch: "Sky",
        fill: "#dbe9f7",
        stroke: "#5d8fc9",
    },
    Drawn {
        item: &RETENTION,
        tool: "r",
        kind: "Rectangle",
        swatch: "Mint",
        fill: "#dff0e3",
        stroke: "#4f9a62",
    },
];

/// Draws `shape` with its tool, sizes and styles it in the panel, then
/// checks the panel and the fill on the screen.
async fn draw_shape(page: &Page, shape: &Drawn) {
    let (x, y) = shape.item.corner;
    let (w, h) = shape.item.size;
    let a = on_screen(page, (x, y)).await;
    let b = on_screen(page, (x + w, y + h)).await;
    clear(page).await;
    drag_tool(page, shape.tool, a, b).await;
    // A new shape opens the editor of its label: `Escape` leaves it empty,
    // then the select tool picks the shape.
    press(page, &[ESCAPE]).await;
    page.focus_canvas().await;
    press(page, &["v"]).await;
    click_canvas(page, on_screen(page, shape.item.inside()).await).await;
    page.wait_announced(shape.kind).await;
    set_field(page, "Width", &w.to_string()).await;
    set_field(page, "Height", &h.to_string()).await;
    swatch(page, "Fill", shape.swatch).await;
    paint(page, "Stroke", shape.stroke).await;
    set_field(page, "Stroke width", "2").await;
    clear(page).await;
    click_canvas(page, on_screen(page, shape.item.inside()).await).await;
    page.wait_announced(shape.kind).await;
    expect_panel(
        page,
        &Reading {
            numbers: &[("Width", w), ("Height", h), ("Stroke width", 2.0)],
            colours: &[("Stroke", shape.stroke)],
            swatch: Some(shape.swatch),
            choices: &[],
        },
        &format!("the style of the {}", shape.kind),
    )
    .await;
    clear(page).await;
    let inside = on_screen(page, shape.item.inside()).await;
    expect_colour(page, inside, shape.fill, "the fill of a drawn shape").await;
}

/// Types `words` into the shape under `item` as its label, in the ink
/// `hex`.
async fn label_shape(page: &Page, item: &Item, kind: &str, words: &str, hex: &str) {
    clear(page).await;
    click_canvas(page, on_screen(page, item.inside()).await).await;
    page.wait_announced(kind).await;
    page.focus_canvas().await;
    // `Enter` opens the editor of the label, which takes the key right
    // behind it.
    press(page, &[ENTER]).await;
    type_text(page, words).await;
    press(page, &[ESCAPE]).await;
    selected_with(page, kind, words).await;
    paint(page, "Text colour", hex).await;
    clear(page).await;
    click_canvas(page, on_screen(page, item.inside()).await).await;
    selected_with(page, kind, words).await;
    expect_panel(
        page,
        &Reading {
            numbers: &[],
            colours: &[("Text colour", hex)],
            swatch: None,
            choices: &[],
        },
        &format!("the ink of {words}"),
    )
    .await;
    clear(page).await;
}

/// The red, green and blue of a colour written `#rrggbb`.
fn rgb(hex: &str) -> [u8; 3] {
    let channel = |i: usize| {
        hex.get(1 + 2 * i..3 + 2 * i)
            .and_then(|c| u8::from_str_radix(c, 16).ok())
            .expect("a colour written #rrggbb")
    };
    [channel(0), channel(1), channel(2)]
}

/// The widest gap per channel between a colour of the seed and its pixel
/// on the screen.
const TOLERANCE: u8 = 10;

/// Whether `seen` shows `want`, within [`TOLERANCE`].
fn shows(seen: [u8; 3], want: [u8; 3]) -> bool {
    seen.iter()
        .zip(want)
        .all(|(s, w)| s.abs_diff(w) <= TOLERANCE)
}

/// Polls the screen until it shows `hex` at `at`, in canvas pixels. A
/// step of the seed that leaves another colour there fails the seed.
async fn expect_colour(page: &Page, at: (f64, f64), hex: &str, step: &str) {
    let deadline = Instant::now() + STEP;
    loop {
        let seen = page.color_at(at).await;
        if shows(seen, rgb(hex)) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "the Toile seed failed at {step}: the board shows {seen:?} at {at:?}, not {hex}"
        );
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
}

/// The names of the inputs, the colour controls and the swatches of the
/// context panel, for the message of a failed step.
async fn panel_labels(page: &Page) -> Value {
    page.browser
        .script(
            "const p = document.querySelector('.ambre-ctx-panel'); if (!p) return 'no panel'; \
             return [...p.querySelectorAll('input, .ambre-color > button, .ambre-swatch')] \
               .map(e => e.tagName + ' ' + e.getAttribute('aria-label'));",
            json!([]),
        )
        .await
}

/// Picks `hex` as the custom colour of the colour control `name` of the
/// context panel, as the native colour picker reports a pick. The seed
/// fails when the panel holds no such control.
async fn paint(page: &Page, name: &str, hex: &str) {
    let (name_js, hex_js) = (
        Value::String(name.to_owned()),
        Value::String(hex.to_owned()),
    );
    let done = until(
        page,
        &format!(
            "const c = [...document.querySelectorAll('.ambre-ctx-panel .ambre-color')] \
               .find(c => c.querySelector('button')?.getAttribute('aria-label') === {name_js}); \
             if (!c) return false; \
             const i = c.querySelector('input[type=color]'); \
             if (!i) {{ c.querySelector('button').click(); return false; }} \
             i.value = {hex_js}; \
             i.dispatchEvent(new Event('input', {{ bubbles: true }})); \
             return true;"
        ),
        STEP,
    )
    .await;
    if !done {
        panic!(
            "the Toile seed failed to paint {name}: the panel holds {}",
            panel_labels(page).await
        );
    }
    // The pick lands once its debounce runs out.
    tokio::time::sleep(Duration::from_millis(600)).await;
}

/// Clicks the swatch `name` of the field `label` of the context panel,
/// as the Fill of a shape offers the colours of the mockup. The seed
/// fails when the panel holds no such swatch.
async fn swatch(page: &Page, label: &str, name: &str) {
    let (label_js, name_js) = (
        Value::String(label.to_owned()),
        Value::String(name.to_owned()),
    );
    let done = until(
        page,
        &format!(
            "const f = [...document.querySelectorAll('.ambre-ctx-panel .ambre-kit-field')] \
               .find(f => f.querySelector('.ambre-kit-label')?.textContent.trim() === {label_js}); \
             const b = f && [...f.querySelectorAll('.ambre-swatch')] \
               .find(b => b.getAttribute('aria-label') === {name_js}); \
             if (!b) return false; \
             if (b.getAttribute('aria-pressed') === 'true') return true; \
             b.click(); return false;"
        ),
        STEP,
    )
    .await;
    if !done {
        panic!(
            "the Toile seed failed to pick the swatch {name} of {label}: the panel holds {}",
            panel_labels(page).await
        );
    }
}

/// Selects nothing, and waits until the board says so. A tool key
/// pressed over a selection acts on it: `T` would edit the words of a
/// selected note. An open colour popover takes the first `Escape`, so
/// `Escape` repeats until the board announces an empty selection.
async fn clear(page: &Page) {
    let deadline = Instant::now() + STEP;
    loop {
        page.focus_canvas().await;
        press(page, &[ESCAPE]).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        if page.announced().await == "Nothing selected" {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "the Toile seed failed to clear the selection: the board announces {:?}",
            page.announced().await
        );
    }
}

/// Waits until the board selects one element of `kind` that holds
/// `words`. The announcement names the kind, and the head of the panel
/// quotes the words: the announcement can name the kind before the
/// words land.
async fn selected_with(page: &Page, kind: &str, words: &str) {
    page.browser
        .wait_for(
            &format!("a {kind} that reads {words:?}"),
            &format!(
                "const l = document.querySelector('.ambre-a11y-live'); \
                 const h = document.querySelector('.ambre-ctx-head'); \
                 return !!l && l.textContent.startsWith({}) \
                   && !!h && h.textContent.includes({});",
                Value::String(kind.to_owned()),
                Value::String(format!("\u{201c}{words}"))
            ),
            STEP,
        )
        .await;
}

/// What the context panel must read once the board selects an element
/// again. It names the number of each input, the colour of each colour
/// control and the pressed fill swatch.
struct Reading<'a> {
    numbers: &'a [(&'a str, f64)],
    colours: &'a [(&'a str, &'a str)],
    swatch: Option<&'a str>,
    choices: &'a [(&'a str, &'a str)],
}

/// Waits until the panel of the selected element reads `want`. The seed
/// selects the element again first, so the panel shows what the board
/// stores, not what the seed typed. A write the board refused fails the
/// seed here.
async fn expect_panel(page: &Page, want: &Reading<'_>, step: &str) {
    let numbers: Vec<Value> = want.numbers.iter().map(|(n, v)| json!([n, v])).collect();
    let colours: Vec<Value> = want
        .colours
        .iter()
        .map(|(n, hex)| json!([n, rgb(hex)]))
        .collect();
    let choices: Vec<Value> = want.choices.iter().map(|(n, c)| json!([n, c])).collect();
    let read = page
        .browser
        .wait_for(
            &format!("the panel after {step}"),
            &format!(
                "const [numbers, colours, swatch, choices] = [{}, {}, {}, {}]; \
                 const p = document.querySelector('.ambre-ctx-panel'); if (!p) return false; \
                 const input = n => [...p.querySelectorAll('input')] \
                   .find(i => i.getAttribute('aria-label') === n); \
                 const ok = numbers.every(([n, v]) => {{ \
                   const i = input(n); \
                   return !!i && Math.abs(parseFloat(i.value) - v) < 0.05; }}) \
                   && colours.every(([n, c]) => {{ \
                     const b = [...p.querySelectorAll('.ambre-color > button')] \
                       .find(b => b.getAttribute('aria-label') === n); \
                     const s = b && getComputedStyle(b.querySelector('.swatch-strip')).backgroundColor; \
                     const got = (s || '').match(/\\d+/g)?.slice(0, 3).map(Number) || []; \
                     return got.length === 3 && got.every((g, k) => Math.abs(g - c[k]) <= 2); }}) \
                   && (swatch === null || [...p.querySelectorAll('.ambre-swatch')] \
                     .some(b => b.getAttribute('aria-label') === swatch \
                       && b.getAttribute('aria-pressed') === 'true')) \
                   && choices.every(([n, c]) => [...p.querySelectorAll('.ambre-select-trigger')] \
                     .some(t => t.getAttribute('aria-label') === n \
                       && t.querySelector('.ambre-select-value')?.textContent.trim() === c)); \
                 return ok;",
                Value::Array(numbers),
                Value::Array(colours),
                want.swatch.map_or(Value::Null, |s| Value::String(s.to_owned())),
                Value::Array(choices),
            ),
            STEP,
        )
        .await;
    assert_eq!(read, json!(true), "the Toile seed failed at {step}");
}

/// Types `text` at the caret, one key at a time.
async fn type_text(page: &Page, text: &str) {
    let typed: Vec<String> = text.chars().map(String::from).collect();
    press(page, &typed.iter().map(String::as_str).collect::<Vec<_>>()).await;
}

/// Enters `value` in the input named `label` of the context panel, as a
/// person types it and confirms it. The seed fails when the panel holds no
/// such input.
async fn set_field(page: &Page, label: &str, value: &str) {
    let (label_js, value_js) = (
        Value::String(label.to_owned()),
        Value::String(value.to_owned()),
    );
    let done = until(
        page,
        &format!(
            "const i = [...document.querySelectorAll('.ambre-ctx-panel input')] \
               .find(i => i.getAttribute('aria-label') === {label_js}); \
             if (!i) return false; \
             i.focus(); i.value = {value_js}; \
             i.dispatchEvent(new Event('input', {{ bubbles: true }})); \
             i.dispatchEvent(new Event('change', {{ bubbles: true }})); \
             i.dispatchEvent(new KeyboardEvent('keydown', {{ key: 'Enter', bubbles: true }})); \
             i.blur(); return true;"
        ),
        STEP,
    )
    .await;
    if !done {
        panic!(
            "the Toile seed failed to set {label}: the panel holds {}",
            panel_labels(page).await
        );
    }
    tokio::time::sleep(Duration::from_millis(400)).await;
}

/// Drags the pointer from `a` to `b`, in canvas pixels, with the tool
/// that `tool` arms.
async fn drag_tool(page: &Page, tool: &str, a: (f64, f64), b: (f64, f64)) {
    let (ox, oy) = page.canvas_origin().await;
    page.focus_canvas().await;
    page.browser.perform(json!([key(tool)])).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    // The bar of the last selection may still cover the start of the drag.
    crate::toile::tests::wait_bare(page, (ox + a.0, oy + a.1)).await;
    page.browser
        .perform(json!([drag((ox + a.0, oy + a.1), (ox + b.0, oy + b.1), 8)]))
        .await;
    tokio::time::sleep(Duration::from_millis(500)).await;
}

/// Sets the board at the zoom of the mockup through the zoom menu of the
/// status bar. Answers whether the menu offered it.
async fn zoom_board(page: &Page) -> bool {
    let zoom = Value::String(BOARD_ZOOM.to_owned());
    let done = until(
        page,
        &format!(
            "const b = document.querySelector('.statusbar-zoom-btn'); \
             if (!b) return false; \
             if (b.textContent.trim().startsWith({zoom})) return true; \
             const i = [...document.querySelectorAll('.statusbar-zoom-item')] \
               .find(i => i.textContent.trim() === {zoom}); \
             if (i) {{ i.click(); return false; }} \
             b.click(); return false;"
        ),
        STEP,
    )
    .await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    done
}

/// The colours of a vertical strip of nine pixels centred on `at`.
async fn strip(page: &Page, at: (f64, f64)) -> Vec<[u8; 3]> {
    let mut seen = Vec::with_capacity(9);
    for dy in -4..=4 {
        seen.push(page.color_at((at.0, at.1 + f64::from(dy))).await);
    }
    seen
}

/// Writes the board of the mockup at its zoom, and checks each step on
/// the screen: a step that fails stops the seed. The user drops
/// `First trial` and `Retention`, draws `Discovery` and paints it. The
/// user places the note and writes the three labels. The user then draws
/// the arrow from `Discovery` to `First trial`.
async fn seed_toile(page: &Page) {
    // The drops land under the pointer at the zoom of the mockup, so the
    // zoom comes first.
    assert!(
        zoom_board(page).await,
        "the Toile seed: the board at {BOARD_ZOOM}"
    );
    let (dx, dy) = DISCOVERY.corner;
    let (dw, dh) = DISCOVERY.size;
    let a = on_screen(page, (dx, dy)).await;
    let b = on_screen(page, (dx + dw, dy + dh)).await;
    crate::toile::tests::draw_rect(page, a, b).await;
    // The drag lands on the screen pixels: the panel sets the size of
    // the mockup on the board.
    set_field(page, "Width", &dw.to_string()).await;
    set_field(page, "Height", &dh.to_string()).await;
    swatch(page, "Fill", "Apricot").await;
    paint(page, "Stroke", "#d98a3d").await;
    set_field(page, "Stroke width", "2").await;
    clear(page).await;
    select(page, "toile", true, 0).await;
    page.wait_announced("Rectangle").await;
    expect_panel(
        page,
        &Reading {
            numbers: &[("Width", dw), ("Height", dh), ("Stroke width", 2.0)],
            colours: &[("Stroke", "#d98a3d")],
            swatch: Some("Apricot"),
            choices: &[],
        },
        "the style of Discovery",
    )
    .await;
    clear(page).await;
    let inside = on_screen(page, DISCOVERY.inside()).await;
    expect_colour(page, inside, "#fbe7d2", "the fill of Discovery").await;

    // The user draws `First trial` with the ellipse tool and `Retention`
    // with the rectangle tool, so each shape holds its label (`CHROME-630`).
    for shape in &DRAWN {
        draw_shape(page, shape).await;
    }

    // A click drops a note of the default size: the panel sizes it.
    let (nx, ny) = NOTE.corner;
    let (nw, nh) = NOTE.size;
    let a = on_screen(page, (nx, ny)).await;
    let b = on_screen(page, (nx + nw, ny + nh)).await;
    drag_tool(page, "n", a, b).await;
    let words = "Customers find the offer mostly by word of mouth.";
    type_text(page, words).await;
    // The first Escape leaves the text. The click waits for the empty
    // selection, which would otherwise land after it and undo it.
    press(page, &[ESCAPE]).await;
    clear(page).await;
    click_canvas(page, on_screen(page, NOTE.centre()).await).await;
    selected_with(page, "Sticky note", words).await;
    set_field(page, "Width", &nw.to_string()).await;
    set_field(page, "Height", &nh.to_string()).await;
    set_field(page, "Rotation", "-2").await;
    swatch(page, "Fill", "Lemon").await;
    paint(page, "Text colour", "#4a4020").await;
    // The mockup sets the note in a serif face of 13 px. The size list
    // steps from 9 pt to 10 pt, and 10 pt is 13.3 px (`CHROME-393`).
    choose(page, "Font", NOTE_FACE).await;
    choose(page, "Font size", NOTE_SIZE).await;
    clear(page).await;
    click_canvas(page, on_screen(page, NOTE.centre()).await).await;
    selected_with(page, "Sticky note", words).await;
    expect_panel(
        page,
        &Reading {
            numbers: &[("Width", nw), ("Height", nh), ("Rotation", -2.0)],
            colours: &[("Text colour", "#4a4020")],
            swatch: Some("Lemon"),
            choices: &[("Font", NOTE_FACE), ("Font size", NOTE_SIZE)],
        },
        "the style of the note",
    )
    .await;
    clear(page).await;
    let inside = on_screen(page, NOTE.inside()).await;
    expect_colour(page, inside, "#fff3a8", "the note").await;

    // The user types each label into its shape, so the board counts the
    // items of the mockup (`CHROME-630`.
    for (item, kind, words, ink) in [
        (&DISCOVERY, "Rectangle", "Discovery", "#5b3412"),
        (&FIRST_TRIAL, "Ellipse", "First trial", "#1d3c63"),
        (&RETENTION, "Rectangle", "Retention", "#1f4a2b"),
    ] {
        label_shape(page, item, kind, words, ink).await;
    }

    // The arrow leaves the right side of `Discovery` for the left side
    // of `First trial`, as the mockup draws it. The connector tool takes
    // `A` (`CHROME-292`). Each end lies inside its shape, by the dot of its
    // side: elsewhere an end holds on to the edge under the pointer.
    let from = on_screen(page, (dx + dw - 3.0, dy + dh / 2.0)).await;
    let (_, ey) = FIRST_TRIAL.centre();
    let to = on_screen(page, (FIRST_TRIAL.corner.0 + 6.0, ey)).await;
    let middle = on_screen(
        page,
        (
            (dx + dw + FIRST_TRIAL.corner.0) / 2.0,
            (dy + dh / 2.0 + ey) / 2.0,
        ),
    )
    .await;
    let before = strip(page, middle).await;
    drag_tool(page, "a", from, to).await;
    // Escape disarms the tool, so the clicks of the shots select.
    clear(page).await;
    let deadline = Instant::now() + STEP;
    loop {
        let after = strip(page, middle).await;
        if after.iter().zip(&before).any(|(a, b)| !shows(*a, *b)) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the Toile seed failed at the arrow: the board shows {after:?} at {middle:?}"
        );
        tokio::time::sleep(Duration::from_millis(150)).await;
    }

    // The mockup strokes its arrow 2 px wide in the muted ink
    // (`CHROME-392`). The middle lies on the arrow: the strip above
    // read the arrow there.
    select_arrow(page, middle).await;
    paint(page, "Stroke", ARROW_INK).await;
    set_field(page, "Stroke width", "2").await;
    clear(page).await;
    select_arrow(page, middle).await;
    expect_panel(
        page,
        &Reading {
            numbers: &[("Stroke width", 2.0)],
            colours: &[("Stroke", ARROW_INK)],
            swatch: None,
            choices: &[],
        },
        "the style of the arrow",
    )
    .await;
    clear(page).await;
    seed_frames(page).await;
}

/// The frames of the mockup's board panel, each with the count of items
/// it holds, as the Frames section names them (`CHROME-620`).
const FRAMES: [(&str, usize); 2] = [("Customer journey", 5), ("Loose ideas", 9)];

/// How far the board slides left before the drop, in screen pixels. The
/// frames then land right of every item, so no shot shows one. The mockup
/// draws none either.
const FRAMES_PAN: i64 = 1000;

/// Where the user drops the frames, in canvas pixels. The point lies on the
/// open board, left of the context panel: the browser gives a file to what
/// lies under the pointer.
const FRAMES_DROP: (f64, f64) = (600.0, 40.0);

/// The side of a note inside a frame, and the step between two notes, in
/// board units.
const FRAME_NOTE: f64 = 100.0;
const FRAME_STEP: f64 = 130.0;

/// A Miro export that holds the frames of the mockup, side by side, each
/// filled with as many notes as its panel row counts. The board import is
/// the one way a user lands a frame on a board (`CHROME-620`).
fn frames_board() -> Vec<u8> {
    let mut data = Vec::new();
    let mut left = 0.0;
    for (f, (title, count)) in FRAMES.iter().enumerate() {
        let cols = 3.0_f64;
        let rows = (*count as f64 / cols).ceil();
        let (w, h) = (cols * FRAME_STEP + 30.0, rows * FRAME_STEP + 30.0);
        let id = format!("f{f}");
        data.push(json!({
            "id": id,
            "type": "frame",
            "data": { "title": title, "format": "custom" },
            "style": { "fillColor": "#ffffff" },
            "position": { "x": left + w / 2.0, "y": h / 2.0, "origin": "center", "relativeTo": "canvas_center" },
            "geometry": { "width": w, "height": h },
        }));
        for n in 0..*count {
            let (c, r) = ((n % 3) as f64, (n / 3) as f64);
            data.push(json!({
                "id": format!("{id}n{n}"),
                "type": "sticky_note",
                "data": { "content": format!("<p>Idea {}</p>", n + 1), "shape": "square" },
                "style": { "fillColor": "light_yellow" },
                "position": {
                    "x": 15.0 + c * FRAME_STEP + FRAME_NOTE / 2.0,
                    "y": 15.0 + r * FRAME_STEP + FRAME_NOTE / 2.0,
                    "origin": "center", "relativeTo": "parent_top_left"
                },
                "geometry": { "width": FRAME_NOTE, "height": FRAME_NOTE },
                "parent": { "id": id },
            }));
        }
        left += w + FRAME_STEP;
    }
    let total = data.len();
    serde_json::to_vec(&json!({ "type": "cursor-list", "limit": total, "size": total, "total": total, "data": data }))
        .expect("the frames serialize")
}

/// Drops the frames of the mockup right of the drawing. It then waits until
/// the Frames section of the board panel names each one with its count.
async fn seed_frames(page: &Page) {
    let (x, y) = page.canvas_origin().await;
    let at = (x + FRAMES_DROP.0, y + FRAMES_DROP.1);
    page.browser
        .perform(json!([{ "type": "wheel", "id": "wheel", "actions": [
            { "type": "scroll", "x": at.0 as i64, "y": at.1 as i64,
              "deltaX": FRAMES_PAN, "deltaY": 0, "duration": 0 }
        ] }]))
        .await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    page.drop_file(
        FRAMES_DROP,
        "frames.json",
        "application/json",
        &frames_board(),
    )
    .await;
    let want = json!(
        FRAMES
            .iter()
            .map(|(title, count)| format!("{title}{count} items"))
            .collect::<Vec<_>>()
    );
    let landed = until(
        page,
        &format!(
            "const want = {want}; \
             const rows = [...document.querySelectorAll('.ambre-kit-frame')] \
               .map(b => b.textContent.replace(/\\s+/g, '')); \
             return want.every(w => rows.includes(w.replace(/\\s+/g, '')));"
        ),
        STEP,
    )
    .await;
    assert!(
        landed,
        "the Toile seed failed at the frames: the panel lacks {want}"
    );
}

/// The ink of the arrow of the mockup: its muted token of the light theme.
const ARROW_INK: &str = "#595248";

/// The face and the size the seed sets on the note, as the panel names
/// them.
const NOTE_FACE: &str = "Serif";
const NOTE_SIZE: &str = "10";

/// Selects the arrow under `at`, in canvas pixels, and waits until the
/// panel names it.
async fn select_arrow(page: &Page, at: (f64, f64)) {
    click_canvas(page, at).await;
    page.browser
        .wait_for(
            "the panel of the arrow",
            "const h = document.querySelector('.ambre-ctx-head'); \
             return !!h && h.textContent.trim().startsWith('Arrow');",
            STEP,
        )
        .await;
}

/// Picks the entry `choice` of the list named `label` of the context
/// panel. The seed fails when the panel holds no such list or entry.
async fn choose(page: &Page, label: &str, choice: &str) {
    let (label_js, choice_js) = (
        Value::String(label.to_owned()),
        Value::String(choice.to_owned()),
    );
    let done = until(
        page,
        &format!(
            "const t = [...document.querySelectorAll('.ambre-ctx-panel .ambre-select-trigger')] \
               .find(t => t.getAttribute('aria-label') === {label_js}); \
             if (!t) return false; \
             if (t.querySelector('.ambre-select-value')?.textContent.trim() === {choice_js}) return true; \
             const o = [...t.closest('.ambre-select').querySelectorAll('.ambre-select-option')] \
               .find(o => [...o.childNodes].filter(n => !n.classList?.contains('ambre-select-hint')) \
                 .map(n => n.textContent).join('').trim() === {choice_js}); \
             if (o) {{ o.click(); return false; }} \
             t.click(); return false;"
        ),
        STEP,
    )
    .await;
    if !done {
        panic!(
            "the Toile seed failed to choose {choice} in {label}: the panel holds {}",
            panel_labels(page).await
        );
    }
    tokio::time::sleep(Duration::from_millis(400)).await;
}

/// Seeds what the mockup shows. The user opens a document of each kind
/// and writes its content through the commands of the app. The user then
/// invites the two peers into each, and names each document from the
/// home screen once it leaves it.
pub(crate) async fn seed(c: &Cast) -> Vec<Doc> {
    let page = &c.me;
    emulate(&page.browser, &DESKTOP, "light").await;
    let mut docs = Vec::new();
    for (kind, _) in DOCS {
        // Only the launcher seeds the defaults of a new document. A letter
        // takes its body, a workbook its locale and a board its grid
        // (`CHROME-619`). The user creates each one there.
        page.create_new(kind).await;
        let url = page
            .browser
            .script("return location.href;", json!([]))
            .await
            .as_str()
            .expect("the address of the document")
            .to_owned();
        match kind {
            "prose" => seed_prose(page).await,
            "trame" => seed_trame(page).await,
            "toile" => seed_toile(page).await,
            _ => panic!("no application {kind}"),
        }
        invite(page, &c.names.bruno).await;
        let invite_path = invite(page, &c.names.chloe).await;
        rename(page, kind).await;
        docs.push(Doc {
            kind,
            url,
            invite: invite_path,
        });
    }
    docs
}

/// Opens `doc` on the pages of the two peers, from the invite link, so
/// the user meets them in the document.
pub(crate) async fn join(c: &Cast, doc: &Doc) {
    for peer in [&c.bruno, &c.chloe] {
        peer.browser
            .goto(&format!("{}{}", peer.origin, doc.invite))
            .await;
        peer.wait_canvas().await;
    }
}

/// Opens `doc` on the user's page, at the zoom of the mockup for a board
/// and for a letter.
pub(crate) async fn open_doc(page: &Page, doc: &Doc) {
    page.browser.goto(&doc.url).await;
    page.wait_canvas().await;
    match doc.kind {
        "toile" => {
            zoom_board(page).await;
        }
        "prose" => {
            zoom_letter(page).await;
        }
        _ => {}
    }
}

/// The zoom the mockup draws its page at: an A4 page 794 px wide.
const LETTER_ZOOM: &str = "100%";

/// Sets the letter at the zoom of the mockup through the zoom menu of the
/// status bar, as the shots open a letter (`CHROME-394`). Answers whether
/// the menu offered it: a phone shows no zoom menu.
async fn zoom_letter(page: &Page) -> bool {
    let zoom = Value::String(LETTER_ZOOM.to_owned());
    let done = until(
        page,
        &format!(
            "const b = document.querySelector('.statusbar-zoom-btn'); \
             if (!b || b.closest('[hidden]') || !b.checkVisibility()) return false; \
             const i = [...document.querySelectorAll('.statusbar-zoom-item')] \
               .find(i => i.textContent.trim() === {zoom}); \
             if (i) {{ i.click(); return false; }} \
             if (b.textContent.trim().startsWith({zoom}) \
               && !document.querySelector('.statusbar-zoom-item')) return true; \
             b.click(); return false;"
        ),
        Duration::from_secs(4),
    )
    .await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    done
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
        // The ruler of a Prose page, with the caret in the text. Both
        // hide it by default, and this state shows it.
        if kind == "prose" {
            out.push(("ruler", false));
        }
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
        "ruler" => {
            let ok = click_el(page, ".ambre-statusbar [aria-label=\"Ruler\"]").await;
            page.focus_canvas().await;
            page.browser
                .script(
                    "const c = document.querySelector('.ambre-canvas'); \
                     const r = c.getBoundingClientRect(); \
                     const at = { bubbles: true, clientX: r.left + r.width / 2, \
                       clientY: r.top + 180, pointerId: 1, isPrimary: true, button: 0 }; \
                     c.dispatchEvent(new PointerEvent('pointerdown', at)); \
                     c.dispatchEvent(new PointerEvent('pointerup', at));",
                    json!([]),
                )
                .await;
            (!ok).then_some("no-ruler-toggle")
        }
        "panel-closed" => {
            let ok = until(page, &click(".ambre-ctx-collapse"), STEP).await;
            (!ok).then_some("panel-open")
        }
        "file" => {
            click_el(page, ".ambre-brand .ambre-header-menu-button").await;
            None
        }
        // Export opens its submenu beside the Ambre menu, and a sheet on
        // a phone (`CHROME-300`, `CHROME-302`).
        "file-export" => {
            click_el(page, ".ambre-brand .ambre-header-menu-button").await;
            click_el(page, ".ambre-menu-export").await;
            None
        }
        "account" => {
            click_el(page, ".ambre-account-menu .ambre-header-menu-button").await;
            None
        }
        "zoom" => {
            let ok = click_el(page, ".statusbar-zoom-btn").await;
            (!ok).then_some("no-zoom-menu")
        }
        "palette" => {
            click_el(page, ".ambre-command-search").await;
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
        // The properties of the document open the sheet of the document
        // (`CHROME-268`). The insert button opens the Insert sheet
        // (`CHROME-473`). The formatting button of Prose, or Show all of
        // the quick sheet, opens the sheet of the selection (`CHROME-475`).
        "doc-sheet" => (!click_el(page, ".ambre-doc-props").await).then_some("no-doc-props"),
        "insert-sheet" => (!click_el(page, ".ambre-fab").await).then_some("no-insert-button"),
        "format-sheet" => {
            let opener = ".ambre-quick-all, .ambre-prose-text-bar [aria-label=\"Formatting\"]";
            (!click_el(page, opener).await).then_some("no-format-opener")
        }
        other => panic!("no state {other} in the mockup"),
    }
}

/// Closes what [`open_over`] opened, and opens the panel again.
async fn close_over(page: &Page, state: &str) {
    if state == "ruler" {
        click_el(page, ".ambre-statusbar [aria-label=\"Ruler\"]").await;
    }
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
               .forEach(b => b.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }))); \
             document.querySelectorAll('.ambre-ctx-sheet-close, .ambre-sheet-scrim[data-open=\"true\"]') \
               .forEach(b => { if (b.checkVisibility()) b.click(); });",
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
    const ruler = q('[data-view=ruler]'); \
    if (ruler && (ruler.getAttribute('aria-pressed') === 'true') !== (over === 'ruler')) ruler.click(); \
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

/// The seed of the chrome screenshots lands what the mockup shows and the
/// app can hold (`CHROME-347` to `CHROME-352`).
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
#[cfg_attr(
    feature = "firefox",
    ignore = "sizes the window through the DevTools Protocol, which Firefox does not speak"
)]
async fn the_seed_holds_the_content_of_the_chrome_mockup() {
    let c = cast(Names::fresh(), None).await;
    // The seed renames each document, and waits until its card shows the
    // name the rename sent.
    let docs = seed(&c).await;
    let page = &c.me;
    for doc in &docs {
        join(&c, doc).await;
        open_doc(page, doc).await;
        let avatar = page
            .browser
            .script(
                "const a = document.querySelector('.ambre-account-menu .ambre-avatar'); \
                 return a && a.textContent;",
                json!([]),
            )
            .await;
        assert_eq!(avatar.as_str(), Some("AM"), "the avatar on {}", doc.kind);
        match doc.kind {
            "prose" => {
                for figure in LETTER_FIGURES {
                    assert!(counted(page, figure).await, "the letter counts {figure}");
                }
                assert!(zoom_letter(page).await, "the letter at {LETTER_ZOOM}");
            }
            "trame" => {
                assert_eq!(tabs(page).await, SHEETS, "the tabs of the workbook");
                // A pass scrolls the grid away from its origin, and the
                // selection of the shots still lands on B2:D5.
                click_canvas(page, (170.0, 54.0)).await;
                press(page, &[PAGE_DOWN, PAGE_DOWN, PAGE_DOWN]).await;
                select(page, "trame", true, 0).await;
                // The panel names the range and the number format of
                // its cells. The thousands pattern of the workbook reads
                // as Number with grouped thousands, as in the mockup.
                page.browser
                    .wait_for(
                        "the panel of B2:D5",
                        "const p = document.querySelector('.ambre-ctx-panel'); \
                         if (!p) return false; \
                         const list = [...p.querySelectorAll('.ambre-select-trigger')] \
                           .find(t => t.getAttribute('aria-label') === 'Number format'); \
                         const group = [...p.querySelectorAll('button')] \
                           .find(b => b.getAttribute('aria-label') === 'Group thousands'); \
                         return p.innerText.includes('B2:D5') \
                           && p.innerText.includes('12 cells') \
                           && list?.querySelector('.ambre-select-value')?.textContent.trim() === 'Number' \
                           && group?.getAttribute('aria-pressed') === 'true';",
                        STEP,
                    )
                    .await;
                // The launcher gave the workbook the locale of its
                // creator, so the aggregate groups its thousands
                // (`CHROME-619`, `LOCALE-019`).
                page.browser
                    .wait_for(
                        "the grouped sum of B2:D5",
                        "const s = document.querySelector('.ambre-statusbar'); \
                         return !!s && s.innerText.includes('12,580');",
                        STEP,
                    )
                    .await;
            }
            "toile" => {
                assert!(zoom_board(page).await, "the board at {BOARD_ZOOM}");
                // The launcher gave the board the grid of a new one, and
                // the panel of the board names it (`CHROME-619`).
                page.browser
                    .wait_for(
                        "the grid of a new board",
                        "const p = document.querySelector('.ambre-ctx-panel'); \
                         return !!p && p.innerText.includes('20 px');",
                        STEP,
                    )
                    .await;
                // The three shapes and the note, each frame and its notes:
                // the band counts what the mockup reads (`CHROME-630`).
                let items: usize = 4 + FRAMES.iter().map(|(_, count)| count + 1).sum::<usize>();
                assert!(
                    counted(page, &format!("{items} items")).await,
                    "the band of the board counts the items of the mockup"
                );
                select(page, "toile", true, 0).await;
                page.wait_announced("Rectangle, Discovery").await;
                page.focus_canvas().await;
                chord(page, &[CONTROL], "a").await;
                // The three shapes and the note of the mockup, each label
                // inside its shape, then each frame and the notes it holds
                // (`CHROME-620`, `CHROME-630`). The arrow joins two items and
                // counts as none.
                let framed: usize = FRAMES.iter().map(|(_, count)| count + 1).sum();
                page.wait_announced(&format!("{} elements selected", 4 + framed))
                    .await;
            }
            other => panic!("no application {other}"),
        }
    }
    // The two peers stand in the last document, so the user's share
    // dialog lists them as members.
    for name in [&c.names.bruno, &c.names.chloe] {
        let name = Value::String(name.clone());
        page.browser
            .wait_for(
                &format!("{name} among the members"),
                &format!(
                    "const i = document.querySelector('.ambre-share-member-name'); \
                     if (!i || !i.checkVisibility()) {{ \
                       document.querySelector('.ambre-header-end .ambre-primary-button').click(); \
                       return false; }} \
                     return [...document.querySelectorAll('.ambre-share-member-name')] \
                       .some(e => e.textContent.includes({name}));"
                ),
                STEP,
            )
            .await;
    }
}

/// The recipe chrome-shots runs this test. The seed writes to the
/// database that `SHOTS_DATABASE_URL` names. Each application, theme,
/// device and state writes four files to the shots directory: the app
/// shot, the render, the pair and the measures.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "writes the chrome screenshots for a person; run just chrome-shots"]
async fn write_the_chrome_shots() {
    let database = std::env::var("SHOTS_DATABASE_URL").expect(
        "SHOTS_DATABASE_URL names an empty database: run just chrome-shots, which makes one",
    );
    let dir = shots_dir();
    let c = cast(Names::mockup(), Some(database)).await;
    let docs = seed(&c).await;
    let page = &c.me;
    let mockup = open_mockup().await;
    let mut written = Vec::new();
    for doc in &docs {
        let kind = doc.kind;
        join(&c, doc).await;
        emulate(&page.browser, &DESKTOP, "light").await;
        open_doc(page, doc).await;
        let words = if kind == "prose" {
            words_to_target(page).await
        } else {
            0
        };
        for theme in ["light", "dark"] {
            emulate(&page.browser, &DESKTOP, theme).await;
            app_theme(page, theme).await;
            for device in [&DESKTOP, &PHONE] {
                emulate(&page.browser, device, theme).await;
                // A board opens on the camera of its canvas, so each
                // device opens the board again.
                // A letter takes the zoom of the mockup again.
                match kind {
                    "toile" => open_doc(page, doc).await,
                    "prose" => {
                        zoom_letter(page).await;
                    }
                    _ => {}
                }
                tokio::time::sleep(Duration::from_millis(1200)).await;
                for (state, selected) in states(device, kind) {
                    select(page, kind, selected, words).await;
                    let closest = open_over(page, state).await;
                    tokio::time::sleep(Duration::from_millis(700)).await;
                    let app = capture(&page.browser, None).await;
                    let render = mockup_shot(&mockup, kind, device, state, selected, theme).await;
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
                    close_over(page, state).await;
                }
            }
        }
    }
    println!(
        "CHROME-SHOTS {}",
        json!({ "dir": dir.display().to_string(), "app": written })
    );
}
