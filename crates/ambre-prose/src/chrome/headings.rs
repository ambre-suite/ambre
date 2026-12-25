//! The headings list beside the canvas, a sheet on a phone
//! (`features/ambre-spec-prose-viewport.md section 2`, the headings list on
//! screen).
//!
//! The view lays the elements out itself, once a frame at most. A component
//! would compile a view of its own for each row and each signal, and cost the
//! Main wasm four times as much.

use std::cell::Cell;
use std::rc::Rc;

use ambre_chrome::IconButton;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use leptos::wasm_bindgen::closure::Closure;
use web_sys::Element;

use super::signals::ProseSignals;
use crate::message::{BlockId, HeadingEntry};
use crate::ui::headings::{HeadingAsk, HeadingsDock, HeadingsList};

/// What the reader did in the list, until the next frame reads it.
#[derive(Clone, Copy)]
enum Act {
    /// Pressed the row at this place.
    Press(usize),
    /// Pressed Escape, the close button or the page behind the sheet.
    Close,
}

/// The parts of the list that never change. The words go in as text.
const PARTS: &str = "<span class=ambre-sheet-grab></span><header><h2></h2>\
    <button type=button class=ambre-icon-button data-look=ghost><svg viewBox='0 0 24 24' \
    width=1em height=1em fill=none stroke=currentColor stroke-width=2 stroke-linecap=round \
    aria-hidden=true><path d='M18 6 6 18M6 6l12 12'/></svg></button></header><ul></ul>\
    <p class=ambre-headings-none><b></b><span></span></p>";

/// The elements of one opening. They leave the page with it.
struct Panel {
    scrim: Element,
    nav: Element,
    rows: Element,
    act: Rc<Cell<Option<Act>>>,
    /// What the rows show today.
    entries: Vec<HeadingEntry>,
    here: Option<BlockId>,
    _listener: Closure<dyn FnMut(web_sys::Event)>,
}

impl Drop for Panel {
    fn drop(&mut self) {
        self.scrim.remove();
        self.nav.remove();
    }
}

/// Give the keyboard focus to `el`. The cast is unchecked: an element of
/// another realm (a frame) fails an `instanceof` check.
fn focus(el: Option<Element>) {
    if let Some(el) = el {
        let _ = el.unchecked_ref::<web_sys::HtmlElement>().focus();
    }
}

/// Read a click or a key in the list. The arrows, Home and End move the focus
/// at once (`PROSE-UI-562`); the rest waits for the frame.
fn heard(ev: &web_sys::Event, act: &Cell<Option<Act>>) -> Option<()> {
    let el: Element = ev.target()?.unchecked_into();
    let row = el.closest("li").ok()?;
    if ev.type_() == "click" {
        if let Some(mut row) = row {
            let mut at = 0;
            while let Some(above) = row.previous_element_sibling() {
                row = above;
                at += 1;
            }
            act.set(Some(Act::Press(at)));
        } else if el
            .closest("header button,.ambre-sheet-scrim")
            .ok()?
            .is_some()
        {
            act.set(Some(Act::Close));
        }
        return Some(());
    }
    let rows = || {
        el.closest("nav")
            .ok()?
            .and_then(|nav| nav.query_selector("ul").ok()?)
    };
    let to = match ev.unchecked_ref::<web_sys::KeyboardEvent>().key().as_str() {
        "Escape" => {
            act.set(Some(Act::Close));
            None
        }
        "ArrowDown" => row?.next_element_sibling(),
        "ArrowUp" => row?.previous_element_sibling(),
        "Home" => rows()?.first_element_child(),
        "End" => rows()?.last_element_child(),
        _ => return None,
    };
    ev.prevent_default();
    ev.stop_propagation();
    focus(to?.first_element_child());
    Some(())
}

impl Panel {
    /// Put an empty list in `body`, the row of the page that holds the canvas
    /// and the context panel.
    fn open(body: &Element) -> Option<Self> {
        let page = body.owner_document()?;
        let scrim = page.create_element("div").ok()?;
        let nav = page.create_element("nav").ok()?;
        nav.set_inner_html(PARTS);
        let part = |selector| nav.query_selector(selector).ok().flatten();
        let title = ambre_commands::tr!("Headings");
        part("h2")?.set_text_content(Some(title));
        part("b")?.set_text_content(Some(ambre_commands::tr!("No headings yet")));
        part("p span")?.set_text_content(Some(ambre_commands::tr!(
            "A line in the style Heading 1 shows here."
        )));
        let close = ambre_commands::tr!("Close");
        let button = part("button")?;
        for (el, name, value) in [
            (&button, "aria-label", close),
            (&button, "title", close),
            (&scrim, "class", "ambre-sheet-scrim"),
            (&scrim, "data-open", "true"),
            (&nav, "class", "ambre-headings"),
            (&nav, "aria-label", title),
        ] {
            el.set_attribute(name, value).ok()?;
        }
        let act = Rc::new(Cell::new(None));
        let told = Rc::clone(&act);
        let listener = Closure::<dyn FnMut(web_sys::Event)>::new(move |ev| {
            let _ = heard(&ev, &told);
        });
        for (el, event) in [(&scrim, "click"), (&nav, "click"), (&nav, "keydown")] {
            el.add_event_listener_with_callback(event, listener.as_ref().unchecked_ref())
                .ok()?;
            body.append_child(el).ok()?;
        }
        Some(Self {
            rows: part("ul")?,
            scrim,
            nav,
            act,
            entries: Vec::new(),
            here: None,
            _listener: listener,
        })
    }

    /// The row the Tab key reaches: the heading in view, else the first one.
    fn stop(&self) -> Option<Element> {
        self.rows.query_selector("[tabindex='0']").ok().flatten()
    }

    /// Show `entries`, and mark the one the reader is in (`PROSE-UI-553`). A
    /// row keeps its element, so it keeps the keyboard focus too.
    fn show(&mut self, entries: &[HeadingEntry], here: Option<BlockId>) -> Option<()> {
        if self.entries == entries && self.here == here {
            return None;
        }
        let page = self.rows.owner_document()?;
        let top = entries.iter().map(|e| e.level.get()).min().unwrap_or(1);
        let stop = entries.iter().position(|e| Some(e.block_id) == here);
        while self.rows.child_element_count() as usize > entries.len() {
            self.rows.last_element_child()?.remove();
        }
        let mut next = self.rows.first_element_child();
        for (at, entry) in entries.iter().enumerate() {
            let row = if let Some(row) = next {
                row
            } else {
                let row = page.create_element("li").ok()?;
                row.set_inner_html("<button type=button><span></span></button>");
                self.rows.append_child(&row).ok()?;
                row
            };
            let level = entry.level.get();
            let button = row.first_element_child()?;
            button
                .first_element_child()?
                .set_text_content(Some(&entry.text));
            let name = ambre_commands::trf!("{}, level {}", entry.text, level);
            let tab = if at == stop.unwrap_or(0) { "0" } else { "-1" };
            for (attribute, value) in [
                // The policy of the page refuses a `style` attribute.
                ("data-depth", (level - top).to_string().as_str()),
                ("title", &entry.text),
                ("aria-label", &name),
                ("tabindex", tab),
                ("aria-current", "location"),
            ] {
                button.set_attribute(attribute, value).ok()?;
            }
            if stop != Some(at) {
                button.remove_attribute("aria-current").ok()?;
            }
            next = row.next_element_sibling();
        }
        // A long list keeps the heading in view in sight (`PROSE-UI-554`). An
        // edit alone leaves the list where the reader scrolled it.
        if (self.here != here || self.entries.is_empty())
            && let Some(row) = self.stop()
        {
            let to = web_sys::ScrollIntoViewOptions::new();
            to.set_block(web_sys::ScrollLogicalPosition::Nearest);
            row.scroll_into_view_with_scroll_into_view_options(&to);
        }
        self.entries = entries.to_vec();
        self.here = here;
        Some(())
    }
}

/// The headings list of one page view. It holds the elements while the list
/// shows, and what a press asked for until the view takes it.
#[derive(Default)]
pub struct HeadingsColumn {
    panel: Option<Panel>,
    /// Where the list stands (`PROSE-UI-556`). A closed one takes no width
    /// from the canvas.
    pub dock: HeadingsDock,
    /// What the last press asks of the view.
    pub ask: Option<HeadingAsk>,
}

impl HeadingsColumn {
    /// Read what the reader did in the list, which can close it.
    pub fn listen(&mut self, list: RwSignal<HeadingsList>) {
        let Some(panel) = &self.panel else { return };
        let Some(act) = panel.act.take() else { return };
        // The stylesheet lays the scrim out behind the sheet of a phone alone,
        // so the width of a phone stays written there (`CHROME-056`).
        let sheet = panel.scrim.client_height() > 0;
        match act {
            Act::Press(at) => {
                let heading = panel.entries.get(at).map(|entry| entry.block_id);
                self.ask = heading.map(if sheet {
                    HeadingAsk::Show
                } else {
                    HeadingAsk::Go
                });
                if self.dock == HeadingsDock::Docked {
                    return;
                }
            }
            // The page takes the focus back, and a phone keeps its keyboard
            // down.
            Act::Close if !sheet => self.ask = Some(HeadingAsk::Page),
            Act::Close => {}
        }
        list.set(HeadingsList::Closed);
    }

    /// Show the list as `list` says, with the headings of the page and the
    /// place `dock` gives it. `body` finds the element an opening goes in.
    pub fn show(
        &mut self,
        body: impl FnOnce() -> Option<Element>,
        list: RwSignal<HeadingsList>,
        (entries, here): (&[HeadingEntry], Option<BlockId>),
        dock: HeadingsDock,
    ) {
        let state = list.get_untracked();
        if state == HeadingsList::Closed {
            self.panel = None;
            self.dock = HeadingsDock::Floating;
            return;
        }
        if self.panel.is_none() {
            self.panel = body().and_then(|body| Panel::open(&body));
        }
        let Some(panel) = &mut self.panel else { return };
        if self.dock != dock {
            self.dock = dock;
            let _ = panel.nav.set_attribute("data-dock", dock.as_str());
        }
        panel.show(entries, here);
        // The palette asks for the keyboard focus too (`PROSE-UI-561`).
        if state == HeadingsList::Entered {
            let button = || panel.nav.query_selector("button").ok().flatten();
            focus(panel.stop().or_else(button));
            list.set(HeadingsList::Open);
        }
    }
}

/// The toggle of the headings list in the status bar. A press leaves the
/// keyboard focus where it is (`PROSE-UI-552`).
#[component]
pub fn ProseHeadingsToggle(signals: ProseSignals) -> impl IntoView {
    let list = signals.headings_list;
    view! {
        <ambre_chrome::ViewToggle
            icon=icondata::LuTableOfContents
            label=ambre_commands::tr!("Headings")
            title=ambre_commands::tr!("Show the headings")
            pressed=Signal::derive(move || {
                ambre_chrome::Pressed::from_bool(list.get() != HeadingsList::Closed)
            })
            command=crate::ui::commands::HEADINGS
            on_press=Callback::new(move |()| list.update(|list| *list = list.toggled()))
        />
    }
}

/// The button of the headings list on a phone, in the chip of the zoom
/// (`PROSE-UI-559`).
#[component]
pub fn ProseHeadingsButton(signals: ProseSignals) -> impl IntoView {
    view! {
        <IconButton
            icon=icondata::LuTableOfContents
            label=ambre_commands::tr!("Headings")
            class="ambre-headings-open"
            look=ambre_chrome::IconLook::Ghost
            on_press=Callback::new(move |()| signals.headings_list.set(HeadingsList::Entered))
        />
    }
}
