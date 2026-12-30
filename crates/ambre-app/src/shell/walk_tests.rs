//! A walk over every control of a page. It lists each button, each entry of a
//! menu and each chord a user meets, presses each one, and reads what came of
//! it. The walk of each application stands on it.
//!
//! A control is dead when its press sends nothing, opens nothing and changes
//! nothing. The page is read before the first menu opens, so a menu that only
//! closes behind its entry is no effect.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

use leptos::wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;

use super::page::{all, document};
use ambre_chrome::commands::{Command, Key, KeyBinding, ModifierKeys};
use ambre_core::Flags;

/// The width a walk lays the page out for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Width {
    Desktop,
    Phone,
}

/// The stylesheet of the shell on the page of the test, for as long as it
/// lives. The window of the runner has one width, so each width query is
/// settled in the text.
pub(super) struct Styled(web_sys::Element);

impl Styled {
    /// The sheets of the shell, with the style of the page around it and the
    /// faces of [`super::faces`]. A measure is then the one a user gets.
    pub(super) async fn whole(width: Width) -> Self {
        super::faces::load_faces().await;
        let page = include_str!("../../index.html");
        let (_, page) = page.split_once("<style>").unwrap();
        let (page, _) = page.split_once("</style>").unwrap();
        let css = [
            page,
            include_str!("../../../ambre-canvas/src/theme.css"),
            include_str!("../../styles.css"),
            // What the runner writes in the body stands before the page.
            "body > :has(~ [data-page]) { display: none; }",
        ]
        .join("\n");
        Self::sheet(&super::faces::faced(&css), width)
    }

    fn sheet(css: &str, width: Width) -> Self {
        let on_phone = |is: bool| {
            if is == (width == Width::Phone) {
                "(grid: 0)"
            } else {
                "(grid: 1)"
            }
        };
        let css = css
            .replace("(pointer: coarse)", on_phone(true))
            .replace("(hover: none)", on_phone(true));
        let css = css.replace("(prefers-reduced-motion: reduce)", "(grid: 0)");
        let css = settled(&css, "(max-", on_phone(true));
        let css = settled(&css, "(min-", on_phone(false));
        let sheet = document().create_element("style").unwrap();
        sheet.set_text_content(Some(&css));
        document().head().unwrap().append_child(&sheet).unwrap();
        Self(sheet)
    }
}

/// `css` with each width query that starts with `head` read as `answer`.
fn settled(css: &str, head: &str, answer: &str) -> String {
    let mut parts = css.split(head);
    let mut out = parts.next().unwrap().to_owned();
    for part in parts {
        match part
            .strip_prefix("width:")
            .and_then(|rest| rest.split_once(')'))
        {
            Some((_, rest)) => out.extend([answer, rest]),
            None => out.extend([head, part]),
        }
    }
    out
}

impl Drop for Styled {
    fn drop(&mut self) {
        self.0.remove();
    }
}

/// What the browser is asked for during a walk, recorded and never served: a
/// file picker, a window, the clipboard, a download, a link followed.
pub(super) struct Browser;

impl Browser {
    pub(super) fn record() -> Self {
        run("const heard = [];
             const undo = [];
             const swap = (on, name, by) => {
               const own = Object.getOwnPropertyDescriptor(on, name);
               Object.defineProperty(on, name, { value: by, configurable: true, writable: true });
               undo.push(() => own ? Object.defineProperty(on, name, own) : delete on[name]);
             };
             const click = HTMLElement.prototype.click;
             swap(HTMLInputElement.prototype, 'click', function () {
               if (this.type === 'file') heard.push('picker'); else click.call(this);
             });
             swap(window, 'open', () => { heard.push('window'); return null; });
             swap(window, 'print', () => heard.push('print'));
             swap(document, 'execCommand', (what) => { heard.push(what); return true; });
             swap(window, 'EyeDropper', class {
               open() { heard.push('colour'); return new Promise(() => {}); }
             });
             // What waits for the next frame, or for a gesture to end, runs
             // before the walk reads the page. A later press must not get it.
             const timer = window.setTimeout;
             swap(window, 'setTimeout', (then, after, ...rest) =>
               timer(then, after > 250 ? after : 0, ...rest));
             swap(window, 'requestAnimationFrame', (then) =>
               timer(() => then(performance.now()), 0));
             const own_now = performance.now.bind(performance);
             let skipped = 0;
             swap(performance, 'now', () => own_now() + skipped);
             swap(window, 'cancelAnimationFrame', (id) => clearTimeout(id));
             const board = navigator.clipboard;
             if (board) for (const name of ['read', 'readText', 'write', 'writeText']) {
               swap(board, name, () => { heard.push(name); return new Promise(() => {}); });
             }
             // The user refuses the microphone, at once: a real browser answers
             // after a time that no two walks share.
             const media = navigator.mediaDevices;
             if (media) {
               const refused = () => Promise.reject(new DOMException('', 'NotAllowedError'));
               for (const name of ['getUserMedia', 'getDisplayMedia']) swap(media, name, refused);
               swap(media, 'enumerateDevices', () => Promise.resolve([]));
             }
             const link = (event) => {
               const to = event.target.closest && event.target.closest('a[href]');
               if (!to || event.defaultPrevented) return;
               event.preventDefault();
               heard.push('link');
             };
             window.addEventListener('click', link);
             undo.push(() => window.removeEventListener('click', link));
             window.ambreWalk = { heard, undo, skip: () => { skipped += 1000; } };");
        Self
    }

    fn heard(&self) -> usize {
        run("return window.ambreWalk.heard.length;")
            .as_f64()
            .unwrap() as usize
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        run("for (const undo of window.ambreWalk.undo) undo();
             delete window.ambreWalk;");
    }
}

fn run(body: &str) -> JsValue {
    js_sys::Function::new_no_args(body)
        .call0(&JsValue::NULL)
        .unwrap()
}

/// What the page shows: its elements, its fields, its address and its focus.
pub(super) fn shot() -> String {
    run("let at = document.querySelector('[data-page]');
         let out = location.pathname + location.search;
         for (at = at && at.nextSibling; at; at = at.nextSibling) out += at.outerHTML || '';
         for (const field of document.querySelectorAll('input, textarea, select')) {
           if (!field.matches('.ambre-input')) out += '|' + field.value + field.checked;
         }
         let nth = new Map();
         const typing = document.activeElement.matches('.ambre-input');
         out += '|typing ' + typing;
         const at_field = document.activeElement;
         if (at_field.matches('input, textarea') && !at_field.matches('.ambre-input')) {
           out += '|in ' + at_field.getAttribute('aria-label');
         }
         return out.replace(/[0-9a-f]{8}-[0-9a-f-]{27}|(ambre-[a-z-]+|hc|leptos)-[0-9]+/g, (id) => {
           if (!nth.has(id)) nth.set(id, 'id' + nth.size);
           return nth.get(id);
         });")
    .as_string()
    .unwrap()
}

/// Forget what a page before this one stored.
pub(super) fn forget() {
    run("localStorage.clear(); sessionStorage.clear();");
    ambre_chrome::set_language(ambre_chrome::commands::Locale::En);
}

/// What a walk asks of the page of an application.
pub(super) trait Walked: Sized {
    /// Let the page serve what it was handed.
    async fn settle(&mut self);
    /// How many commands left the page that do more than follow the caret.
    fn sent(&self) -> usize;
    /// How many of them write the document.
    fn writes(&self) -> usize;
    /// What the canvas holds that no element shows: the caret, the selection,
    /// the zoom.
    fn canvas(&self) -> String;
    /// Make the change `how`, and let the page answer.
    async fn stir(&mut self, how: super::kept::Stir);
}

/// A chord of the application, and the key that presses it.
pub(super) struct Chord {
    pub(super) name: Name,
    pub(super) key: String,
    pub(super) mods: Flags<ModifierKeys>,
}

/// The chords of `table`, and the key of the menu.
pub(super) fn chords(table: &[Command]) -> Vec<Chord> {
    let declared = table.iter().flat_map(|command| command.keybindings);
    let menu = KeyBinding::new(ModifierKeys::NONE, Key::ContextMenu);
    let mut all: Vec<Chord> = Vec::new();
    for binding in declared.chain([&menu]) {
        let name = format!("chord {binding}");
        if all.iter().any(|chord| chord.name == name) {
            continue;
        }
        let key = match binding.key {
            Key::Char(key) => key.get().to_string(),
            Key::Space => " ".to_owned(),
            Key::F(key) => key.to_string(),
            key => format!("{key:?}"),
        };
        all.push(Chord {
            name,
            key,
            mods: binding.mods,
        });
    }
    all
}

/// What is wrong with a control.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Fault {
    /// Its press sends, opens and changes nothing.
    Dead,
    /// It has no accessible name.
    Nameless,
    /// It shows enabled to a reader, and the page refuses its press or writes.
    Refused,
}

/// A control as a walk finds it again: the class that styles it and its name.
type Name = String;

/// The elements a user presses. A field that takes text is read for its name
/// alone.
const CONTROLS: &str = "button, a[href], input, select, textarea, [role^=menuitem], \
                        [role=option], [role=tab], [role=radio], [role=checkbox], \
                        [role=switch], [role=button]";

/// The controls no selection changes: the menu of the application, the
/// account, the share of the document. One walk of a state presses them.
const COMMON: &str = "[aria-label='Ambre menu'], [aria-label='Account'], \
                      .ambre-header .ambre-primary-button, .statusbar-zoom-btn";

/// The grids whose cells do one thing at another place. Their first cell
/// stands for them all.
const SAMPLED: &[&str] = &[
    "ambre-prose-picker-cell",
    "ambre-swatch",
    "ambre-select-option",
    "ambre-sign",
    "tile",
    "colour",
];

/// The controls the page shows and enables now, in order.
fn controls() -> Vec<(Name, web_sys::HtmlElement)> {
    let mut found: Vec<(Name, web_sys::HtmlElement)> = Vec::new();
    for el in all(CONTROLS) {
        if !on_screen(&el) || disabled(&el) || el.class_name().contains("ambre-input") {
            continue;
        }
        let class = el.class_name();
        let class = class
            .split_whitespace()
            .find(|class| !["ambre-icon-button", "ambre-action"].contains(class))
            .or(class.split_whitespace().next())
            .unwrap_or(&el.tag_name())
            .to_owned();
        let class = if accessible_name(&el).starts_with('#') {
            "colour".to_owned()
        } else {
            class
        };
        let cell = format!("{class} ");
        if SAMPLED.contains(&class.as_str())
            && found.iter().any(|(name, _)| name.starts_with(&cell))
        {
            continue;
        }
        let own = format!("{class} {:?}", accessible_name(&el));
        let same = |name: &Name| name.split(" #").next() == Some(&own);
        let nth = found.iter().filter(|(name, _)| same(name)).count();
        let name = if nth == 0 {
            own
        } else {
            format!("{own} #{nth}")
        };
        found.push((name, el));
    }
    found
}

fn on_screen(el: &web_sys::HtmlElement) -> bool {
    let visible = js_sys::Function::new_with_args(
        "el",
        "const box = el.getBoundingClientRect();
         return box.width > 0 && box.height > 0
           && el.checkVisibility({ visibilityProperty: true });",
    );
    visible.call1(&JsValue::NULL, el).unwrap().is_truthy()
}

fn disabled(el: &web_sys::HtmlElement) -> bool {
    el.closest(":disabled, [aria-disabled='true'], [inert]")
        .unwrap()
        .is_some()
}

/// The name a screen reader says, or an empty text.
fn accessible_name(el: &web_sys::HtmlElement) -> String {
    let read = js_sys::Function::new_with_args(
        "el",
        "const text = (from) => {
           const copy = from.cloneNode(true);
           for (const mute of copy.querySelectorAll('svg, kbd, [aria-hidden=true], [role=tooltip]')) {
             mute.remove();
           }
           return copy.textContent.trim();
         };
         const row = el.querySelector('.ambre-palette-label');
         if (row) return row.textContent.trim();
         const by = el.getAttribute('aria-labelledby');
         const from = by && by.split(' ').map((id) => document.getElementById(id));
         const label = from ? from.filter(Boolean).map(text).join(' ') : '';
         return el.getAttribute('aria-label') || label || (el.labels && el.labels.length
           ? text(el.labels[0]) : '') || (el.matches('input, select, textarea') ? '' : text(el))
           || el.getAttribute('title') || '';",
    );
    read.call1(&JsValue::NULL, el).unwrap().as_string().unwrap()
}

/// Whether a user presses `el`, and does not type in it.
fn pressed(el: &web_sys::HtmlElement) -> bool {
    el.dyn_ref::<web_sys::HtmlInputElement>()
        .map_or(!el.matches("select, textarea").unwrap(), |input| {
            ["checkbox", "radio", "button", "submit", "file"].contains(&input.type_().as_str())
        })
}

/// Whether `el` states the choice made, whose press changes nothing by right.
fn chosen(el: &web_sys::HtmlElement) -> bool {
    el.matches(
        "[aria-checked=true]:is([role=radio], [role=option]), \
                .ambre-select-option[aria-selected=true], \
                .ambre-sign-tab[aria-pressed=true]",
    )
    .unwrap()
}

/// Whether `el` is an entry of a list that closes behind each press.
fn entry(el: &web_sys::HtmlElement) -> bool {
    el.matches("[role^=menuitem], [role=option]").unwrap()
}

/// Press `el` as a pointer does, once a user scrolled it into sight.
pub(super) fn press(el: &web_sys::HtmlElement) {
    let near = web_sys::ScrollIntoViewOptions::new();
    near.set_block(web_sys::ScrollLogicalPosition::Nearest);
    near.set_inline(web_sys::ScrollLogicalPosition::Nearest);
    el.scroll_into_view_with_scroll_into_view_options(&near);
    let init = web_sys::PointerEventInit::new();
    init.set_bubbles(true);
    init.set_cancelable(true);
    init.set_button(0);
    let at = el.get_bounding_client_rect();
    init.set_client_x((at.left() + at.width() / 2.0) as i32);
    init.set_client_y((at.top() + at.height() / 2.0) as i32);
    for kind in ["pointerdown", "mousedown", "pointerup", "mouseup"] {
        let event = web_sys::PointerEvent::new_with_event_init_dict(kind, &init).unwrap();
        el.dispatch_event(&event).unwrap();
    }
    el.click();
}

/// What a walk reads beside the page.
#[derive(Clone, Copy)]
pub(super) struct Visit {
    /// The user reads the document and cannot write it.
    pub(super) reads: bool,
    /// The walk presses the controls no selection changes too.
    pub(super) common: bool,
    /// The first words of the panel, when they name what is selected.
    pub(super) head: Option<&'static str>,
    /// The width the page is laid out for.
    pub(super) width: Width,
}

/// The controls the runner asked for, one part of a name a step, or none for a
/// whole walk. `scripts/walk.py --press` hands them on behind the name of the
/// browser, as nothing else of the runner reaches the page.
fn asked() -> Vec<String> {
    let agent = web_sys::window().unwrap().navigator().user_agent().unwrap();
    let Some((_, path)) = agent.split_once(" ambre-press/") else {
        return Vec::new();
    };
    let path = js_sys::decode_uri_component(path).unwrap();
    let steps = String::from(path).to_lowercase();
    steps
        .split('>')
        .map(|step| step.trim().to_owned())
        .collect()
}

/// Whether `way` goes through the controls `asked`, as far as both go.
fn follows(way: &[Name], asked: &[String]) -> bool {
    way.iter()
        .zip(asked)
        .all(|(step, part)| step.to_lowercase().contains(part))
}

/// What a walk found and what it cost.
#[derive(Default, Debug)]
pub(super) struct Report {
    pub(super) faults: Vec<(Fault, String)>,
    pub(super) presses: usize,
    /// The controls a second visit did not find again.
    pub(super) lost: Vec<String>,
    pub(super) opened: usize,
    /// The walk pressed the controls it was asked for alone.
    pub(super) partial: bool,
    /// What is wrong with the look of the screens, each with the first way to
    /// a screen that shows it.
    pub(super) flaws: BTreeMap<super::look::Flaw, String>,
    /// How many screens were read, and the time that took in milliseconds.
    pub(super) screens: usize,
    pub(super) reading: f64,
    /// The controls built again while they showed, and the time that took to
    /// read in milliseconds.
    pub(super) rebuilt: super::kept::Found,
    pub(super) keeping: f64,
}

/// The sections of the panel that stand open, each with whether its head is in
/// view.
fn sections() -> Vec<(String, bool)> {
    let read = run(
        "return [...document.querySelectorAll('[data-section]:not([data-folded=true])')].map((el) => {
           const head = (el.querySelector('.ambre-ctx-section-head') || el).getBoundingClientRect();
           const list = el.closest('.ambre-ctx-sections')?.getBoundingClientRect() || head;
           const seen = head.top >= Math.max(list.top, 0) - 1
             && head.bottom <= Math.min(list.bottom, innerHeight) + 1;
           return [el.dataset.section, seen || head.width === 0];
         });",
    );
    js_sys::Array::from(&read)
        .iter()
        .map(|one| {
            let one = js_sys::Array::from(&one);
            (one.get(0).as_string().unwrap(), one.get(1).is_truthy())
        })
        .collect()
}

/// The section that holds the keyboard focus.
fn focused_section() -> Option<String> {
    let active = document().active_element()?;
    let section = active.closest("[data-section]").ok().flatten()?;
    section.get_attribute("data-section")
}

/// Report the sections the last step of `way` opened when it brings none of
/// them into view: the press then seems dead (`CHROME-745`). A section that
/// stood already answers the press once it shows with the focus.
fn read_opened(report: &mut Report, visit: Visit, before: &[(String, bool)], way: &[Name]) {
    if !super::look::reads(visit.width) {
        return;
    }
    let mut opened = sections();
    let focused = focused_section();
    if opened
        .iter()
        .any(|(key, seen)| *seen && focused.as_ref() == Some(key))
    {
        return;
    }
    opened.retain(|(key, _)| !before.iter().any(|(known, _)| known == key));
    let unseen = !opened.is_empty() && opened.iter().all(|(_, seen)| !seen);
    if let (true, Some((section, _)), Some(last)) = (unseen, opened.first(), way.last()) {
        let flaw = super::look::Flaw {
            kind: "unseen".to_owned(),
            who: section.clone(),
            text: last.clone(),
            detail: "opened out of view".to_owned(),
        };
        report.flaws.entry(flaw).or_insert_with(|| way.join(" > "));
    }
}

/// Read the look of the screen that stands, once for each screen.
fn read_look(report: &mut Report, visit: Visit, read: &mut HashSet<String>, way: &[Name]) {
    if !super::look::reads(visit.width) || !read.insert(shot()) {
        return;
    }
    let clock = web_sys::window().unwrap().performance().unwrap();
    let began = clock.now();
    for flaw in super::look::look() {
        let same = |known: &super::look::Flaw| {
            (&known.kind, &known.who, &known.text) == (&flaw.kind, &flaw.who, &flaw.text)
        };
        if !report.flaws.keys().any(same) {
            report.flaws.insert(flaw, way.join(" > "));
        }
    }
    report.screens += 1;
    report.reading += clock.now() - began;
}

/// Make each change of [`super::kept::Stir`] to `page`, and report the controls
/// it builds again.
async fn stir_all<P: Walked>(report: &mut Report, page: &mut P) {
    for how in super::kept::Stir::ALL {
        super::kept::hold();
        page.stir(how).await;
        calm(page).await;
        super::kept::compare(&mut report.rebuilt, how.name(), "the first screen");
    }
}

/// Walk the page `open` answers. `chords` lists the chords of the
/// application, each with the way to press it.
pub(super) async fn walk<P: Walked>(
    open: impl AsyncFn() -> P,
    chords: &[Chord],
    visit: Visit,
) -> Report {
    let mut report = Report::default();
    let browser = Browser::record();
    let mut page = Box::pin(open()).await;
    calm(&mut page).await;
    report.opened = 1;
    if let Some(head) = visit.head {
        let shown = super::page::texts(".ambre-ctx-head").join(" ");
        assert!(
            shown.starts_with(head),
            "the panel reads {shown:?}, not {head:?}"
        );
    }
    let start = shot();
    let asked = asked();
    report.partial = !asked.is_empty();
    let mut looks = HashSet::new();
    read_look(&mut report, visit, &mut looks, &[]);
    let caret = page.canvas();
    let clock = web_sys::window().unwrap().performance().unwrap();
    Box::pin(stir_all(&mut report, &mut page)).await;
    drop(page);
    page = Box::pin(open()).await;
    calm(&mut page).await;
    same(&page, &start, &caret);
    report.opened += 1;
    let mut seen: HashSet<Name> = HashSet::new();
    let mut read: HashSet<Name> = HashSet::new();
    let mut ways: VecDeque<Vec<Name>> = VecDeque::new();
    for (name, el) in controls() {
        note(&mut report, &name, &el, &[]);
        seen.insert(name.clone());
        if pressed(&el) && !chosen(&el) && (visit.common || !el.matches(COMMON).unwrap()) {
            ways.push_back(vec![name]);
        }
    }
    ways.extend(chords.iter().map(|chord| vec![chord.name.clone()]));
    let first = ways.iter().any(|way| follows(way, &asked));
    assert!(first, "no control is named {asked:?}, of {ways:#?}");
    ways.retain(|way| follows(way, &asked));
    while let Some(way) = ways.pop_front() {
        if shot() != start || page.canvas() != caret {
            drop(page);
            page = Box::pin(open()).await;
            calm(&mut page).await;
            same(&page, &start, &caret);
            report.opened += 1;
        }
        let (sent, writes, heard) = (page.sent(), page.writes(), browser.heard());
        let (last, before) = way.split_last().unwrap();
        for step in before {
            Box::pin(step_on(&mut page, step, chords)).await;
        }
        let opened = shot();
        let stood = sections();
        let shown: HashSet<Name> = controls().into_iter().map(|(name, _)| name).collect();
        let chord = chords.iter().any(|chord| chord.name == *last);
        let closes = chord
            || controls()
                .iter()
                .any(|(name, el)| name == last && !entry(el));
        let began = clock.now();
        super::kept::hold();
        report.keeping += clock.now() - began;
        let Some(took) = Box::pin(step_on(&mut page, last, chords)).await else {
            report.lost.push(way.join(" > "));
            continue;
        };
        report.presses += 1;
        let began = clock.now();
        super::kept::compare(&mut report.rebuilt, "press", &way.join(" > "));
        report.keeping += clock.now() - began;
        let now = shot();
        let moved = now != opened && (now != start || (closes && !before.is_empty()));
        let acted = page.sent() != sent || browser.heard() != heard || page.canvas() != caret;
        if took && !moved && !acted {
            report.faults.push((Fault::Dead, way.join(" > ")));
        }
        // A chord shows nowhere as enabled, and its refusal is a notice.
        let shown_enabled = !chord;
        let refused = super::page::texts(".ambre-toast-message")
            .iter()
            .any(|words| words == super::commands::read_only_words());
        if visit.reads && shown_enabled && (refused || page.writes() != writes) {
            report.faults.push((Fault::Refused, way.join(" > ")));
        }
        read_look(&mut report, visit, &mut looks, &way);
        read_opened(&mut report, visit, &stood, &way);
        let wrote = page.writes() != writes || page.canvas() != caret;
        for (name, el) in controls() {
            if shown.contains(&name) || seen.contains(&name) {
                continue;
            }
            if read.insert(name.clone()) {
                note(&mut report, &name, &el, &way);
            }
            // What a written document shows is no page a second visit finds.
            if wrote {
                continue;
            }
            seen.insert(name.clone());
            let next = [way.clone(), vec![name]].concat();
            if pressed(&el) && !chosen(&el) && way.len() < 4 && follows(&next, &asked) {
                ways.push_back(next);
            }
        }
        // What the way opened must stand while another member writes.
        if way.len() == 1 && moved && !wrote && super::kept::opened() {
            super::kept::hold();
            Box::pin(page.stir(super::kept::Stir::Member)).await;
            calm(&mut page).await;
            let way = way.join(" > ");
            super::kept::compare(&mut report.rebuilt, "member, open", &way);
            drop(page);
            page = Box::pin(open()).await;
            calm(&mut page).await;
            report.opened += 1;
            continue;
        }
        for _ in 0..way.len() {
            if shot() == start && page.canvas() == caret {
                break;
            }
            let to = document().active_element().unwrap().unchecked_into();
            super::page::send_key(&to, "Escape", ModifierKeys::NONE);
            page.settle().await;
        }
    }
    report
}

/// Fail unless the page opened again is the page of the start. Every press on a
/// page that differs by itself would pass for one with an effect.
fn same<P: Walked>(page: &P, start: &str, caret: &str) {
    for (what, was, is) in [("page", start, shot()), ("canvas", caret, page.canvas())] {
        let same = was.chars().zip(is.chars()).take_while(|(a, b)| a == b);
        let at = same.count().saturating_sub(80);
        let around = |text: &str| text.chars().skip(at).take(240).collect::<String>();
        assert!(
            was == is,
            "the {what} opened again differs: {:?}, then {:?}",
            around(was),
            around(&is)
        );
    }
}

/// Let the page do all that it has put off.
pub(super) async fn calm<P: Walked>(page: &mut P) {
    for _ in 0..3 {
        page.settle().await;
        run("window.ambreWalk.skip();");
        super::page::wait(0).await;
    }
    page.settle().await;
}

/// Report `el` if it has no name.
fn note(report: &mut Report, name: &str, el: &web_sys::HtmlElement, way: &[Name]) {
    if accessible_name(el).is_empty() {
        let way = [way, &[name.to_owned()]].concat().join(" > ");
        report.faults.push((Fault::Nameless, way));
    }
}

/// Take one step of a way. Answers whether the page took it, or `None` when
/// the step is not on the page.
async fn step_on<P: Walked>(page: &mut P, step: &str, chords: &[Chord]) -> Option<bool> {
    let took = if let Some(chord) = chords.iter().find(|chord| chord.name == step) {
        super::page::send_key(&super::page::el(".ambre-input"), &chord.key, chord.mods)
    } else {
        let (_, el) = controls().into_iter().find(|(name, _)| name == step)?;
        press(&el);
        true
    };
    calm(page).await;
    Some(took)
}

/// Controls a walk finds at fault, all for one cause.
pub(super) struct Gap<At: 'static> {
    pub(super) cause: &'static str,
    /// Whether a walk meets them there.
    pub(super) at: fn(At) -> bool,
    pub(super) controls: &'static [&'static str],
}

/// Hold the controls at fault in `report` against `gaps`, which name a dead one
/// by its name alone. A control no gap names
/// fails the walk, and so does a gap the walk no longer meets: the list only
/// shrinks.
fn faults<At: Copy>(report: &Report, at: At, gaps: &[&[Gap<At>]]) -> Result<(), String> {
    if !report.lost.is_empty() {
        return Err(format!("not found again: {:#?}", report.lost));
    }
    // Each fault by its name, with the way a user takes to it.
    let named = |(fault, way): &(Fault, String)| {
        let last = way.split(" > ").last().unwrap();
        let name = match fault {
            Fault::Dead => last.to_owned(),
            Fault::Nameless => format!("nameless: {last}"),
            Fault::Refused => format!("refused: {last}"),
        };
        (name, way.clone())
    };
    let ways: HashMap<String, String> = report.faults.iter().map(named).collect();
    let met: HashSet<String> = ways.keys().cloned().collect();
    let here = gaps.iter().copied().flatten().filter(|gap| (gap.at)(at));
    let known: HashSet<String> = here
        .flat_map(|gap| gap.controls)
        .map(|name| (*name).to_owned())
        .collect();
    let new: BTreeMap<_, _> = ways
        .iter()
        .filter(|(name, _)| !known.contains(*name))
        .collect();
    let causes = |name: &&String| {
        let mut held = gaps.iter().copied().flatten();
        let named = held.find(|gap| (gap.at)(at) && gap.controls.contains(&name.as_str()));
        (name.to_string(), named.map(|gap| gap.cause))
    };
    let closed: Vec<_> = known.difference(&met).map(|name| causes(&name)).collect();
    // A walk of some controls cannot tell that a gap is closed.
    (new.is_empty() && (closed.is_empty() || report.partial))
        .then_some(())
        .ok_or_else(|| {
            format!(
                "at fault, and no gap names it: {new:#?}\na gap to take off the list: {closed:#?}"
            )
        })
}

/// What a walk of `app` holds: each control does something, keeps its element
/// and shows no new flaw. It fails with all it found, and not with the first.
pub(super) fn settle<At: Copy>(
    (app, width): (&str, Width),
    report: &Report,
    at: At,
    gaps: &[&[Gap<At>]],
    again: &[super::kept::Again<At>],
) {
    let held = [
        faults(report, at, gaps),
        super::kept::settle(app, report, at, again),
        super::look::settle_look(app, width, report),
    ];
    let failed: Vec<_> = held.into_iter().filter_map(Result::err).collect();
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}
