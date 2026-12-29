//! What a walk reads of the elements of a page. A control that still shows after
//! a change must be the element that showed before (`CHROME-753`).

use std::collections::{BTreeMap, BTreeSet};
use wasm_bindgen::prelude::*;

/// A change a walk makes to the page, beside its presses.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Stir {
    /// The user selects another thing of the same kind.
    Move,
    /// The user selects more.
    Widen,
    /// Another member writes away from the selection.
    Member,
    /// Another member writes in what is selected.
    MemberHere,
}

impl Stir {
    /// The changes a walk makes to the first screen, in order.
    pub(super) const ALL: [Self; 4] = [Self::Member, Self::MemberHere, Self::Move, Self::Widen];

    /// The word of the report.
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Move => "move",
            Self::Widen => "widen",
            Self::Member => "member",
            Self::MemberHere => "member here",
        }
    }
}

/// Where a control was built again: what changed, the region it stands in and
/// the outermost element that left with it.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) struct Rebuilt {
    pub(super) by: &'static str,
    pub(super) place: String,
    pub(super) root: String,
}

/// The controls built again at each place, with the first way that did it.
pub(super) type Found = BTreeMap<Rebuilt, (BTreeSet<String>, String)>;

/// Hold the controls that show now, for the next [`compare`].
pub(super) fn hold() {
    let hold = format!("{SHOWN} window.ambreKept = shown();");
    let _ = js_sys::Function::new_no_args(&hold)
        .call0(&JsValue::NULL)
        .unwrap();
}

/// Add to `found` each control [`hold`] kept that shows as another element.
pub(super) fn compare(found: &mut Found, by: &'static str, way: &str) {
    let compare = format!("{SHOWN} {COMPARE}");
    let lost = js_sys::Function::new_no_args(&compare)
        .call0(&JsValue::NULL)
        .unwrap();
    for one in js_sys::Array::from(&lost).iter() {
        let one = js_sys::Array::from(&one);
        let part = |nth| one.get(nth).as_string().unwrap();
        let at = Rebuilt {
            by,
            place: part(0),
            root: part(1),
        };
        let entry = found
            .entry(at)
            .or_insert_with(|| (BTreeSet::new(), way.to_owned()));
        entry.0.insert(part(2));
    }
}

/// Whether a menu, a dialog or a popover stands over the page.
pub(super) fn opened() -> bool {
    super::page::document()
        .query_selector(
            "[role=dialog], dialog[open], [role=menu][data-open=true], [role=listbox], \
             [class*=popover], [class*=palette]",
        )
        .unwrap()
        .is_some()
}

/// Places whose controls a change builds again by right, all for one cause.
pub(super) struct Again<At: 'static> {
    pub(super) cause: &'static str,
    /// Whether a walk meets them there.
    pub(super) at: fn(At) -> bool,
    /// Each place, as its region and the outermost element: `page > bar`.
    pub(super) places: &'static [&'static str],
}

/// Hold what `report` found built again against `known`, which names the places.
/// A place no line names fails the walk, and so does a line the walk no longer
/// meets: the list only shrinks (`CHROME-753`).
pub(super) fn settle<At: Copy>(
    app: &str,
    report: &super::walk::Report,
    at: At,
    known: &[Again<At>],
) -> Result<(), String> {
    say(app, report);
    let named = |one: &Rebuilt| format!("{} > {}", one.place, one.root);
    let here = |place: String| {
        let mut held = known.iter().filter(|again| (again.at)(at));
        held.any(|again| again.places.contains(&place.as_str()))
    };
    let new: Vec<_> = report
        .rebuilt
        .iter()
        .filter(|(one, _)| !here(named(one)))
        .collect();
    let met: BTreeSet<&str> = report
        .rebuilt
        .keys()
        .map(|one| one.place.as_str())
        .collect();
    let closed: Vec<_> = known
        .iter()
        .filter(|again| (again.at)(at))
        .flat_map(|again| again.places.iter().map(move |place| (place, again.cause)))
        .filter(|(place, _)| !met.contains(**place))
        .collect();
    // A walk of some controls cannot tell that a line is closed.
    (new.is_empty() && (closed.is_empty() || report.partial))
        .then_some(())
        .ok_or_else(|| {
            format!(
                "built again, and no line names it: {new:#?}\n\
                 a line to take off the list: {closed:#?}"
            )
        })
}

/// Print what was found, a line for each place.
fn say(app: &str, report: &super::walk::Report) {
    let cost = format!(
        "kept-read {} {:.0}, {} opened",
        report.presses, report.keeping, report.opened
    );
    web_sys::console::log_1(&JsValue::from_str(&cost));
    for (at, (controls, way)) in &report.rebuilt {
        let first = controls.iter().take(3).cloned().collect::<Vec<_>>();
        let line = format!(
            "kept-new\t{app}\t{}\t{}\t{}\t{}\t{}\tby {way:?}",
            at.by,
            at.place,
            at.root,
            controls.len(),
            first.join(", ")
        );
        web_sys::console::log_1(&JsValue::from_str(&line));
    }
}

/// The controls that show, each with the region it stands in and its name. Two
/// of one name in one region are told apart by their order.
const SHOWN: &str = r#"
const who = (el) => {
  const plain = ['ambre-icon-button', 'ambre-action'];
  const names = [...el.classList];
  return names.find((name) => !plain.includes(name)) || names[0] || el.localName;
};
const place = (el) => {
  for (let at = el.parentElement; at; at = at.parentElement) {
    if (at.dataset.section) return 'section ' + at.dataset.section;
    const role = at.getAttribute('role');
    if (['dialog', 'menu', 'toolbar', 'listbox', 'tablist'].includes(role)
        || ['dialog', 'header', 'footer', 'aside'].includes(at.localName)) {
      return (role || at.localName) + ' ' + (at.getAttribute('aria-label') || who(at));
    }
  }
  return 'page';
};
const shown = () => {
  const held = new Map();
  const nth = new Map();
  for (const el of document.querySelectorAll('button, a[href], input, select, textarea, '
      + '[role^=menuitem], [role=option], [role=tab], [role=radio], [role=checkbox], '
      + '[role=switch], [role=button], [role=slider]')) {
    if (el.matches('.ambre-input')) continue;
    const box = el.getBoundingClientRect();
    if (!box.width || !box.height || !el.checkVisibility({ visibilityProperty: true })) continue;
    const words = el.getAttribute('aria-label') || el.textContent || el.title || el.placeholder || '';
    const name = who(el) + ' "' + words.replace(/\s+/g, ' ').trim().slice(0, 40) + '"';
    const at = place(el);
    const key = at + '|' + name;
    const same = nth.get(key) || 0;
    nth.set(key, same + 1);
    held.set(key + '|' + same, { el, at, name });
  }
  return held;
};
"#;

/// A control is lost when its element left and a new one stands in its stead.
/// A row that moves up in a list did show before, so it is none.
const COMPARE: &str = r#"
const now = shown();
const before = new Set([...window.ambreKept.values()].map((one) => one.el));
const lost = [];
for (const [key, { el, at, name }] of window.ambreKept) {
  const other = now.get(key);
  if (el.isConnected || !other || before.has(other.el)) continue;
  let root = el;
  while (root.parentElement) root = root.parentElement;
  lost.push([at, who(root), name]);
}
return lost;
"#;

fn stand(html: &str) {
    super::page::clear_body();
    super::page::document()
        .body()
        .unwrap()
        .insert_adjacent_html("beforeend", html)
        .unwrap();
}

/// A control built again under the same name is reported, with
/// the outermost element built again with it.
#[wasm_bindgen_test::wasm_bindgen_test]
fn a_control_built_again_is_reported() {
    const BAR: &str = "<div class=\"bar\"><button aria-label=\"Bold\">b</button></div>";
    const LIST: &str = "<ul role=\"menu\"><li><button aria-label=\"Open\">1</button></li>\
                        <li><button aria-label=\"Open\">2</button></li></ul>";
    let run = |html: &str, change: &str| {
        stand(html);
        hold();
        let _ = js_sys::Function::new_no_args(change)
            .call0(&JsValue::NULL)
            .unwrap();
        let mut found = Found::new();
        compare(&mut found, "member", "way");
        found
            .into_iter()
            .map(|(at, (names, _))| (at.place, at.root, names.len()))
            .collect::<Vec<_>>()
    };
    let again = "const at = document.querySelector('.bar'); at.outerHTML = at.outerHTML;";
    let built = vec![("page".to_owned(), "bar".to_owned(), 1)];
    assert_eq!(run(BAR, again), built);
    let gone = "document.querySelector('.bar').remove();";
    assert_eq!(run(BAR, gone), [], "a control that left is none");
    let renamed = "document.querySelector('.bar button').disabled = true;";
    assert_eq!(run(BAR, renamed), [], "the same element is none");
    let first = "document.querySelector('li').remove();";
    assert_eq!(run(LIST, first), [], "a row that moves up is none");
    super::page::clear_body();
}
