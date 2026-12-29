//! What a walk reads of the look of each screen it opens: the texts cut, the
//! fonts, the edges and the contrast. It measures, and compares no picture.

use super::page::document;
use super::walk::Width;
use wasm_bindgen::prelude::*;

/// The faces a walk lays its pages out with, whatever fonts the machine has.
/// Each has the name the stylesheet asks for, its file and its weight.
const FACES: &[(&str, &str, &str)] = &[
    ("Ambre Look", "NotoSans-Regular", "400"),
    ("Ambre Look", "NotoSans-Medium", "500"),
    ("Ambre Look", "NotoSans-Bold", "700"),
    ("Ambre Look Mono", "DejaVuSansMono", "400"),
];

/// `css` with the faces of the platform replaced by [`FACES`].
pub(super) fn faced(css: &str) -> String {
    css.replace("system-ui", "\"Ambre Look\"")
        .replace("ui-monospace", "\"Ambre Look Mono\"")
}

/// Load [`FACES`]. A page read before that would be measured in another font.
pub(super) async fn load_faces() {
    let load = js_sys::Function::new_with_args(
        "faces",
        "return Promise.all(faces.map(async ([name, file, weight]) => {
           const known = [...document.fonts].some(
             (face) => face.family.includes(name) && face.weight === weight);
           if (known) return;
           const face = new FontFace(name, `url(/fonts/${file}.ttf)`, { weight });
           document.fonts.add(await face.load());
         })).then(() => document.fonts.ready);",
    );
    let faces: js_sys::Array = FACES
        .iter()
        .map(|&(name, file, weight)| {
            let face = [name, file, weight].map(JsValue::from_str);
            js_sys::Array::from_iter(face.iter())
        })
        .collect();
    let loading = load.call1(&JsValue::NULL, &faces).unwrap();
    wasm_bindgen_futures::JsFuture::from(loading.unchecked_into::<js_sys::Promise>())
        .await
        .expect("the test server holds the faces");
}

/// Whether the window is the one a walk of `width` is measured in.
/// `scripts/walk.py` opens it, and fails a walk that read no look in it. A push
/// opens none, so there a walk presses the controls alone.
pub(super) fn reads(width: Width) -> bool {
    let window = web_sys::window().unwrap();
    let across = window.inner_width().unwrap().as_f64().unwrap();
    let asked = match width {
        Width::Desktop => 1280.0,
        Width::Phone => 390.0,
    };
    (across - asked).abs() < 1.0
}

/// One thing wrong with the look of a screen.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) struct Flaw {
    /// `cut`, `font`, `out`, `under`, `unseen` or `pale`.
    pub(super) kind: String,
    /// The class that styles the element, or its tag.
    pub(super) who: String,
    /// The first words of its text. For `pale`, the theme and the token of the
    /// ink.
    pub(super) text: String,
    /// The measure.
    pub(super) detail: String,
}

/// The flaws a walk may meet, one line each. A line says whether the flaw is
/// accepted or a defect still to repair. Then come the applications, the
/// width, the kind, the class, the text and the cause. A `*` holds for all.
const KNOWN: &str = include_str!("../../../../specs/1-Foundations/ambre-look.tsv");

/// Hold `flaws` of a walk of `app` against [`KNOWN`]. One no line names fails
/// the walk. The lines met go to the console, where `scripts/walk.py` reads
/// them: a whole run of an application that leaves a line unmet fails too.
pub(super) fn settle_look(app: &str, width: Width, report: &super::walk::Report) {
    let width = match width {
        Width::Desktop => "desktop",
        Width::Phone => "phone",
    };
    let known: Vec<(usize, Vec<&str>)> = KNOWN
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.is_empty() && !line.starts_with('#'))
        .map(|(at, line)| (at + 1, line.split('\t').collect()))
        .collect();
    let mut met = std::collections::BTreeSet::new();
    let mut new = Vec::new();
    for (flaw, way) in &report.flaws {
        let line = known.iter().find(|(at, line)| {
            let [_, apps, at_width, kind, who, text, _] = line[..] else {
                panic!(
                    "line {at} of ambre-look.tsv holds {} columns, not 7",
                    line.len()
                );
            };
            let any = |held: &str, own: &str| held == "*" || held == own;
            apps.split(',').any(|one| one == app)
                && any(at_width, width)
                && kind == flaw.kind
                && any(who, &flaw.who)
                && any(text, &flaw.text)
        });
        match line {
            Some((at, _)) => drop(met.insert(*at)),
            None => new.push(format!(
                "look-new\t{app}\t{width}\t{}\t{}\t{}\t{}\tby {way:?}",
                flaw.kind, flaw.who, flaw.text, flaw.detail
            )),
        }
    }
    let said = [
        format!("look-read {} {:.0}", report.screens, report.reading),
        format!("look-met {met:?}"),
    ];
    for line in said.iter().chain(&new) {
        web_sys::console::log_1(&JsValue::from_str(line));
    }
    assert!(
        new.is_empty(),
        "{} flaws no line of ambre-look.tsv names",
        new.len()
    );
}

/// Read the look of the page as it stands, in its two themes.
pub(super) fn look() -> Vec<Flaw> {
    let found = js_sys::Function::new_no_args(LOOK)
        .call0(&JsValue::NULL)
        .unwrap();
    js_sys::Array::from(&found)
        .iter()
        .map(|one| {
            let one = js_sys::Array::from(&one);
            let part = |nth| one.get(nth).as_string().unwrap();
            Flaw {
                kind: part(0),
                who: part(1),
                text: part(2),
                detail: part(3),
            }
        })
        .collect()
}

/// The reading. It ends each transition first, so it never waits a delay.
///
/// A text is `cut` when an ancestor hides a part of it, and neither a scroll,
/// a title nor a tooltip gives it whole. An element is `out` when
/// it passes the edge of the window, or of the box painted under it. A text is
/// `under` when a control stands over it. A text
/// is `pale` under 4.5 to 1, or 3 to 1 when it is large.
const LOOK: &str = r#"
const root = document.documentElement;
const flaws = new Map();
const settle = () => {
  for (const moving of document.getAnimations()) {
    try { moving.finish(); } catch { moving.cancel(); }
  }
};
settle();
const styles = new Map();
const style = (el) => {
  if (!styles.has(el)) styles.set(el, getComputedStyle(el));
  return styles.get(el);
};
const who = (el) => {
  const named = el.closest('[class]') || el;
  const plain = ['ambre-icon-button', 'ambre-action'];
  const names = [...named.classList];
  const own = names.find((name) => !plain.includes(name)) || names[0] || named.localName;
  return named === el || !names.length ? own : own + ' ' + el.localName;
};
const add = (kind, el, text, detail) => {
  const words = text.replace(/\s+/g, ' ').trim().slice(0, 48);
  const key = [kind, who(el), words];
  if (!flaws.has(key.join('|'))) flaws.set(key.join('|'), [...key, detail]);
};
// The page: what follows its mark in the body.
const page = [];
for (let at = document.querySelector('[data-page]')?.nextElementSibling; at; at = at.nextElementSibling) {
  page.push(at);
}
const shown = (el) => el.checkVisibility({ opacityProperty: true, visibilityProperty: true });
// What only a screen reader hears.
const silent = (el) => {
  for (let at = el; at && at !== document.body; at = at.parentElement) {
    if (at.offsetWidth <= 1 && at.offsetHeight <= 1 && style(at).overflow !== 'visible') return true;
  }
  return !!el.closest('[inert], svg, script, style, noscript, option, .ambre-input');
};
// The ancestors that hold `el`, nearest first: a box placed out of the flow
// skips those that do not place it.
const holders = (el, itself) => {
  const held = [];
  let need = itself ? 'static' : style(el).position;
  for (let at = itself ? el : el.parentElement; at && at !== document.body && at !== root; at = at.parentElement) {
    const s = style(at);
    // Such a parent has no box: its rectangle is empty.
    if (s.display === 'contents') continue;
    const frames = s.transform !== 'none' || s.filter !== 'none' || s.backdropFilter !== 'none';
    const places = need === 'fixed' ? frames
      : need === 'absolute' ? frames || s.position !== 'static' : true;
    if (!places) continue;
    held.push([at, need]);
    need = s.position;
  }
  return held;
};
const inner = (el) => {
  const box = el.getBoundingClientRect();
  const s = style(el);
  const side = (name) => parseFloat(s['border' + name + 'Width']) || 0;
  return { left: box.left + side('Left'), right: box.right - side('Right'),
           top: box.top + side('Top'), bottom: box.bottom - side('Bottom') };
};
const paints = (el) => {
  const s = style(el);
  return s.backgroundColor !== 'rgba(0, 0, 0, 0)' || s.boxShadow !== 'none'
    || (parseFloat(s.borderLeftWidth) > 0 && parseFloat(s.borderRightWidth) > 0);
};
// How far a box stands past its edges: past one that hides it, and past one
// it only leaves. A scroll shows the rest, so it holds what is past it.
const past = (box, el, itself) => {
  // A `DOMRect` spreads to nothing: its sides are getters.
  const at = { left: box.left, right: box.right, top: box.top, bottom: box.bottom };
  const over = { hidden: 0, left: 0, by: '' };
  let painted = false;
  for (const [held, need] of holders(el, itself)) {
    const s = style(held);
    const edge = inner(held);
    for (const [low, high, flow] of [['left', 'right', s.overflowX], ['top', 'bottom', s.overflowY]]) {
      const by = Math.max(edge[low] - at[low], at[high] - edge[high]);
      if (flow === 'auto' || flow === 'scroll') {
        at[low] = Math.min(Math.max(at[low], edge[low]), edge[high]);
        at[high] = Math.max(Math.min(at[high], edge[high]), edge[low]);
      } else if (flow !== 'visible') {
        if (by > over.hidden) { over.hidden = by; over.by = who(held); }
        at[low] = Math.min(Math.max(at[low], edge[low]), edge[high]);
        at[high] = Math.max(Math.min(at[high], edge[high]), edge[low]);
      } else if (!painted && need !== 'absolute' && need !== 'fixed' && paints(held) && by > over.left) {
        over.left = by;
        over.by = who(held);
      }
    }
    painted ||= paints(held);
  }
  const by = Math.max(-at.left, at.right - innerWidth, -at.top, at.bottom - innerHeight);
  if (by > over.left) { over.left = by; over.by = 'window'; }
  return over;
};
// Whether `top` stands in a layer opened over `el`: a box out of the flow that
// holds the control and not the text.
const layered = (top, el) => {
  for (let at = top.parentElement; at && !at.contains(el); at = at.parentElement) {
    if (['absolute', 'fixed'].includes(style(at).position)) return true;
  }
  return false;
};
// Whether a box that hides or scrolls its content hides the point.
const hides = (el, x, y) => holders(el, true).some(([held]) => {
  if (style(held).overflow === 'visible') return false;
  const edge = inner(held);
  return x < edge.left || x > edge.right || y < edge.top || y > edge.bottom;
});
const said = (el, text) => {
  for (let at = el; at && !page.includes(at); at = at.parentElement) {
    if ((at.getAttribute('title') || '').includes(text)) return true;
    const tip = document.getElementById(at.getAttribute('aria-describedby') || '');
    if (tip && tip.textContent.includes(text)) return true;
  }
  return false;
};

// The colours, as red, green, blue and alpha from 0 to 1.
const dot = new OffscreenCanvas(1, 1).getContext('2d', { willReadFrequently: true });
const read = new Map();
const colour = (css) => {
  if (!read.has(css)) {
    dot.clearRect(0, 0, 1, 1);
    dot.fillStyle = css;
    dot.fillRect(0, 0, 1, 1);
    read.set(css, [...dot.getImageData(0, 0, 1, 1).data].map((part) => part / 255));
  }
  return read.get(css);
};
const over = (top, under) => {
  const alpha = top[3] + under[3] * (1 - top[3]);
  if (!alpha) return [0, 0, 0, 0];
  const part = (i) => (top[i] * top[3] + under[i] * under[3] * (1 - top[3])) / alpha;
  return [part(0), part(1), part(2), alpha];
};
const light = ([r, g, b]) => {
  const line = (part) => part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
  return 0.2126 * line(r) + 0.7152 * line(g) + 0.0722 * line(b);
};
// The contrast of `ink` on what is painted under `el`, or nothing over a picture.
const contrast = (el, ink) => {
  let text = ink;
  let ground = [0, 0, 0, 0];
  for (let at = el; at; at = at.parentElement) {
    const s = style(at);
    if (s.backgroundImage !== 'none' && ground[3] < 0.99) return null;
    const paint = colour(s.backgroundColor);
    text = over(text, paint);
    ground = over(ground, paint);
    if (ground[3] > 0.99) break;
    const thin = parseFloat(s.opacity);
    text = [text[0], text[1], text[2], text[3] * thin];
    ground = [ground[0], ground[1], ground[2], ground[3] * thin];
  }
  const base = colour(getComputedStyle(root).getPropertyValue('--bg').trim());
  const [a, b] = [light(over(text, base)), light(over(ground, base))];
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
};

// The texts the page shows, each with the element that sets it.
const texts = [];
const fields = [];
// A text with no ground of its own over a canvas belongs to the document the
// canvas paints: it takes the size of that text, goes where it scrolls, and no
// style tells its ground.
const canvases = [...document.querySelectorAll('canvas')]
  .filter((el) => shown(el) && !silent(el)).map((el) => el.getBoundingClientRect());
const drawn = (el) => {
  for (let at = el; at && at !== document.body; at = at.parentElement) {
    if (colour(style(at).backgroundColor)[3] > 0.99) {
      // A canvas in the same box paints over its ground.
      if (!at.querySelector('canvas')) return false;
      break;
    }
  }
  const box = el.getBoundingClientRect();
  const [x, y] = [(box.left + box.right) / 2, (box.top + box.bottom) / 2];
  return canvases.some((at) => x >= at.left && x <= at.right && y >= at.top && y <= at.bottom);
};
for (const top of page) {
  const nodes = document.createTreeWalker(top, NodeFilter.SHOW_TEXT);
  while (nodes.nextNode()) {
    const el = nodes.currentNode.parentElement;
    if (!nodes.currentNode.data.trim() || !shown(el) || silent(el) || drawn(el)) continue;
    texts.push([nodes.currentNode, el]);
  }
  const controls = 'input, select, textarea';
  for (const el of [...(top.matches(controls) ? [top] : []), ...top.querySelectorAll(controls)]) {
    const typed = el.matches('select, textarea, input:not([type]), [type=text], [type=search], [type=number], [type=url], [type=email], [type=password]');
    if (typed && shown(el) && !silent(el)) fields.push(el);
  }
}

const probe = document.createElement('span');
document.body.append(probe);
const family = (css) => {
  probe.style.fontFamily = css;
  return getComputedStyle(probe).fontFamily;
};
const faces = [family('var(--font-sans)'), family('"Ambre Look Mono", monospace')];
probe.style.fontFamily = '';
const sizes = [];
for (const step of ['xs', 'small', 'ui', 'body', 'subheading', 'large', 'heading', 'display', 'hero']) {
  probe.style.fontSize = `var(--font-${step})`;
  sizes.push(getComputedStyle(probe).fontSize);
}
probe.remove();
const fonts = (el, text) => {
  // A row that shows a font by its own look sets the face in its style.
  if (el.closest('[style*=font-family]')) return;
  const s = style(el);
  if (!faces.includes(s.fontFamily)) add('font', el, text, s.fontFamily);
  else if (!sizes.includes(s.fontSize)) add('font', el, text, s.fontSize);
};

for (const [node, el] of texts) {
  const text = node.data.trim();
  fonts(el, text);
  const range = document.createRange();
  range.selectNodeContents(node);
  // A line is read by its middle: its box is taller than its letters.
  const lines = [...range.getClientRects()].filter((line) => line.width > 0);
  let [cut, out, by] = [0, 0, ''];
  for (const line of lines) {
    const middle = (line.top + line.bottom) / 2;
    const read = past({ left: line.left, right: line.right, top: middle, bottom: middle }, el, true);
    if (read.hidden > cut) { cut = read.hidden; by = read.by; }
    if (read.left > out) { out = read.left; by = read.by; }
  }
  const dots = el.scrollWidth > el.clientWidth + 1 && style(el).textOverflow === 'ellipsis';
  if ((cut > 1 || dots) && !said(el, text)) add('cut', el, text, `${cut.toFixed(0)} px by ${by}`);
  if (out > 1) add('out', el, text, `${out.toFixed(0)} px past ${by}`);
  // A layer opened over the page covers it by right. A control that floats
  // alone does not.
  for (const line of lines) {
    const [x, y] = [(line.left + line.right) / 2, (line.top + line.bottom) / 2];
    const top = document.elementFromPoint(x, y)?.closest('button, a[href], input, select, textarea');
    if (top && !top.contains(el) && !layered(top, el) && !hides(el, x, y)) {
      add('under', el, text, `under ${who(top)}`);
    }
  }
}
const name = (el) => el.getAttribute('aria-label') || el.labels?.[0]?.textContent || el.placeholder || '';
for (const el of fields) fonts(el, name(el));
for (const top of page) {
  for (const el of top.querySelectorAll('button, a[href], input, select, textarea, [role=slider]')) {
    if (!shown(el) || silent(el) || drawn(el)) continue;
    const read = past(el.getBoundingClientRect(), el, false);
    const by = Math.max(read.hidden, read.left);
    if (by > 1) add('out', el, name(el) || el.textContent, `${by.toFixed(0)} px past ${read.by}`);
  }
}

const now = root.dataset.theme;
const off = (el) => el.closest(':disabled, [aria-disabled=true]') || el.closest('label')?.control?.disabled;
const inks = ['text', 'text-dim', 'text-faint', 'accent', 'on-accent', 'success', 'warning', 'error', 'info', 'mention'];
for (const theme of ['light', 'dark']) {
  root.dataset.theme = theme;
  settle();
  // The token of an ink, so that one line of the list names one cause.
  const tokens = new Map();
  for (const ink of inks.toReversed()) {
    const css = getComputedStyle(root).getPropertyValue('--' + ink).trim();
    tokens.set(colour(css).join(), ink);
  }
  const judge = (el, ink, text) => {
    if (off(el)) return;
    const s = style(el);
    const size = parseFloat(s.fontSize);
    const floor = size >= 24 || (size >= 18.66 && s.fontWeight >= 700) ? 3 : 4.5;
    const at = contrast(el, colour(ink));
    if (at !== null && at < floor - 0.01) add('pale', el, `${theme} ${tokens.get(colour(ink).join()) || ink}`, `${at.toFixed(2)} to 1, ${text.slice(0, 30)}`);
  };
  for (const [node, el] of texts) {
    if (/[\p{L}\p{N}]/u.test(node.data)) judge(el, style(el).color, node.data.trim());
  }
  for (const el of fields) {
    const empty = !el.value && el.placeholder;
    judge(el, empty ? getComputedStyle(el, '::placeholder').color : style(el).color, name(el));
  }
}
if (now === undefined) delete root.dataset.theme; else root.dataset.theme = now;
settle();
return [...flaws.values()];
"#;

/// A page of `body` under the stylesheets, and the flaws read in it: the kind,
/// the class and the text of each.
async fn flaws_of(body: &str) -> Vec<(String, String, String)> {
    let _styled = super::walk::Styled::whole(Width::Desktop).await;
    super::page::clear_body();
    let mark = document().create_element("i").unwrap();
    mark.set_attribute("data-page", "").unwrap();
    let page = document().create_element("div").unwrap();
    page.set_attribute("style", "position: fixed; inset: 0; background: var(--bg)")
        .unwrap();
    page.set_inner_html(body);
    let to = document().body().unwrap();
    to.append_child(&mark).unwrap();
    to.append_child(&page).unwrap();
    let found = look();
    super::page::clear_body();
    let short = |flaw: Flaw| (flaw.kind, flaw.who, flaw.text);
    found.into_iter().map(short).collect()
}

/// The kind, the class and the text of the flaw a page shows.
type Shows<'a> = Option<(&'a str, &'a str, &'a str)>;

/// Each `body` shows the one flaw beside it, and none when there is none.
async fn hold(cases: &[(&str, Shows<'_>)]) {
    for (body, flaw) in cases {
        let flaw = flaw.map(|(kind, who, text)| (kind.into(), who.into(), text.into()));
        assert_eq!(flaws_of(body).await, Vec::from_iter(flaw), "{body}");
    }
}

/// `CHROME-735`: a text cut short is a flaw, unless a title, a tooltip or a
/// scroll gives the rest.
#[wasm_bindgen_test::wasm_bindgen_test]
async fn a_text_cut_with_no_way_to_read_it_is_a_flaw() {
    const CUT: &str = "width: 60px; overflow: hidden; white-space: nowrap";
    let page = |rest: &str| format!("<p class=\"a\" style=\"{CUT}\" {rest}>Gap between bars</p>");
    let tip = "<span id=\"t\" hidden>Gap between bars</span>";
    let held = format!("<div style=\"{CUT}\"><b class=\"a\">Gap between bars</b></div>");
    hold(&[
        (&page(""), Some(("cut", "a", "Gap between bars"))),
        (&held, Some(("cut", "a", "Gap between bars"))),
        (&page("title=\"Gap between bars\""), None),
        (&(page("aria-describedby=\"t\"") + tip), None),
        (&page("").replace("hidden", "auto"), None),
        (&page("").replace("60px", "300px"), None),
    ])
    .await;
}

/// `CHROME-735`: a control in the font of the browser is a flaw, and so is a
/// size no step of the ladder holds. A row that shows a font is none.
#[wasm_bindgen_test::wasm_bindgen_test]
async fn a_font_the_visual_system_does_not_set_is_a_flaw() {
    let button = |style: &str| format!("<button class=\"a\" style=\"{style}\">Add</button>");
    let flaw = Some(("font", "a", "Add"));
    hold(&[
        (
            &button("font: 13px Arial; color: var(--text); background: var(--bg)"),
            flaw,
        ),
        ("<p class=\"a\" style=\"font-size: 13.5px\">Add</p>", flaw),
        (
            "<p class=\"a\" style=\"font-family: Georgia\">Add</p>",
            None,
        ),
        ("<p class=\"a\">Add</p>", None),
    ])
    .await;
}

/// `CHROME-735`: a control past the edge of the window, or of the panel it
/// stands in, is a flaw. What a scroll brings back is none.
#[wasm_bindgen_test::wasm_bindgen_test]
async fn an_element_out_of_its_panel_or_its_window_is_a_flaw() {
    const LOOKS: &str = "font: var(--font-body) var(--font-sans); color: var(--text); \
                         background: var(--bg)";
    let slab = |style: &str| {
        format!("<button class=\"a\" aria-label=\"Go\" style=\"{LOOKS}; {style}\"></button>")
    };
    let panel = |style: &str, held: &str| {
        format!("<div style=\"width: 200px; background: var(--surface); {style}\">{held}</div>")
    };
    let flaw = Some(("out", "a", "Go"));
    hold(&[
        (&slab("position: fixed; right: -40px; width: 90px"), flaw),
        (&panel("", &slab("width: 240px")), flaw),
        (&panel("overflow: hidden", &slab("width: 240px")), flaw),
        (&panel("overflow: auto", &slab("width: 240px")), None),
        (
            &panel(
                "position: relative",
                &slab("position: absolute; left: 100%; width: 90px"),
            ),
            None,
        ),
        (&panel("", &slab("width: 190px")), None),
        // A set of no box of its own holds nothing.
        (
            &format!(
                "<fieldset style=\"display: contents\">{}</fieldset>",
                slab("width: 90px; margin: 40px")
            ),
            None,
        ),
    ])
    .await;
}

/// `CHROME-735`: a text a control stands over is a flaw. A menu open over the
/// page, and a text a scroll hides, are none.
#[wasm_bindgen_test::wasm_bindgen_test]
async fn a_text_under_a_control_is_a_flaw() {
    let page = |held: &str| {
        format!(
            "<p class=\"a\" style=\"position: absolute; top: 40px; left: 40px; margin: 0\">Add</p>{held}"
        )
    };
    let over = "<button class=\"b\" aria-label=\"New\" style=\"position: absolute; top: 20px; \
                left: 20px; width: 90px; height: 90px\"></button>";
    let menu = "<div style=\"position: absolute; top: 20px; left: 20px\"><button class=\"b\" \
                aria-label=\"New\" style=\"width: 90px; height: 90px\"></button></div>";
    let hidden = format!(
        "<div style=\"height: 20px; overflow: auto\"><p style=\"margin: 25px 45px\">Add</p></div>{over}"
    );
    hold(&[
        (&page(over), Some(("under", "a", "Add"))),
        (&page(menu), None),
        (&hidden, None),
        (&page(""), None),
    ])
    .await;
}

/// `CHROME-735`: a text under 4.5 to 1 on its ground is a flaw, in the theme
/// that shows it so. A control that is off is none.
#[wasm_bindgen_test::wasm_bindgen_test]
async fn a_text_too_pale_is_a_flaw_in_its_theme() {
    let text = |ink: &str, more: &str| {
        format!("<p class=\"a\" style=\"color: {ink}; background: var(--surface); {more}\">Add</p>")
    };
    let off = "<button class=\"a\" disabled style=\"font: var(--font-body) var(--font-sans); \
               color: var(--text-faint)\">Add</button>";
    hold(&[
        (
            &text("#1f1b16", ""),
            Some(("pale", "a", "dark rgb(31, 27, 22)")),
        ),
        (
            &text("#f3efe8", ""),
            Some(("pale", "a", "light rgb(243, 239, 232)")),
        ),
        (&text("var(--text)", ""), None),
        (
            &text("rgb(130, 130, 130)", "font-size: var(--font-display)"),
            None,
        ),
        (off, None),
    ])
    .await;
}

/// A text over a canvas is a part of the document: neither its ground nor its
/// size is of the chrome. A box of the chrome over the canvas is read.
#[wasm_bindgen_test::wasm_bindgen_test]
async fn a_text_over_a_canvas_is_no_text_of_the_chrome() {
    let page = |more: &str| {
        format!(
            "<canvas style=\"position: absolute; inset: 0; width: 100%; height: 100%\"></canvas>\
             <p class=\"a\" style=\"position: absolute; margin: 0; color: #f3efe8; {more}\">Add</p>"
        )
    };
    hold(&[
        (&page("font-size: 14.66px"), None),
        (
            &page("background: var(--surface)"),
            Some(("pale", "a", "light rgb(243, 239, 232)")),
        ),
    ])
    .await;
}
