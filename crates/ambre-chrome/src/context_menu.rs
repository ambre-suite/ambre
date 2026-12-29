// ambre-chrome/src/context_menu.rs
// ============================================================================
// DOM context menu (ambre-spec-chrome.md, CHROME-003).
//
// Opened from the canvas right-click: the launcher's wgpu-side handler reads
// the click point and sets `pos` (the Canvas -> DOM signal). This
// component renders a `role="menu"` popover at those viewport coordinates,
// flipped if it would overflow, with arrow/Home/End/Enter/Escape keyboard
// navigation and close on Escape / click-outside.
//
// Items are registry commands. Selecting one invokes a `StaticKey<Commands>` through
// `on_command`, the same path as the toolbar and shortcuts. A right-click
// "Bold" therefore runs the exact same command, decoupled from the trigger.
// ============================================================================

use ambre_commands::{Chip, Command, Locale, TitleWords};
use ambre_core::{Commands, StaticKey};
use ambre_core::{Css, Point, Px, Vector};
use leptos::html;
use leptos::prelude::*;
use leptos_icons::Icon;

use crate::menu::Checked;
use crate::menu::MenuKey;
use crate::shortcut::Kbd;
use ambre_core::index::Pos;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;

/// One row of the context menu: either a selectable command item (optionally
/// iconed) or a non-interactive group separator (`trame-context-menu`, "grouped,
/// iconed entries with separators"). A separator is skipped by keyboard
/// navigation and carries no command.
#[derive(Clone, PartialEq)]
pub enum MenuEntry {
    /// A selectable command. See [`MenuItem`].
    Item(MenuItem),
    /// Several commands side by side after one caption, such as the emoji of a
    /// reaction. Each is an item of its own for the keys.
    Row(ItemRow),
    /// A horizontal divider between two groups of items.
    Separator,
    /// The note the menu ends on (`CHROME-355`). Not focusable, and it
    /// carries no command.
    Note(MenuNote),
}

/// A caption and the items beside it. The constructor is [`MenuEntry::row`].
#[derive(Clone, PartialEq)]
pub struct ItemRow {
    caption: &'static str,
    items: Vec<MenuItem>,
}

impl ItemRow {
    /// The items of the row, in order.
    #[must_use]
    pub fn items(&self) -> &[MenuItem] {
        &self.items
    }
}

/// The note a context menu of a document page ends on, as the shared chrome
/// mockup writes it (`CHROME-355`). The menu owns the words, so the three
/// applications say the same thing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuNote {
    /// Something is selected: the rows past the clipboard repeat the panel.
    AfterClipboard,
    /// Nothing is selected: the clipboard alone applies.
    ClipboardOnly,
}

impl MenuNote {
    /// The words a person reads at the foot of the menu.
    fn words(self) -> &'static str {
        match self {
            Self::AfterClipboard => {
                ambre_commands::tr!("After the clipboard, each row is also in the context panel.")
            }
            Self::ClipboardOnly => {
                ambre_commands::tr!("Nothing selected: only the clipboard applies.")
            }
        }
    }
}

/// A selectable command row, with an optional leading icon and an optional
/// trailing keybinding chip (shown right-aligned, for example a menu-bar
/// accelerator). A disabled row renders inert: it announces `aria-disabled`
/// and fires no command (`UNDO-006`).
///
/// The fields are private and the one constructor takes the command's
/// description, so a menu cannot show a label of its own (`UI-THREAD-036`).
#[derive(Clone, PartialEq)]
pub struct MenuItem {
    command: StaticKey<Commands>,
    label: String,
    icon: Option<icondata::Icon>,
    /// A character shown in place of the label, which stays its name.
    glyph: Option<String>,
    shortcut: Option<Chip>,
    disabled: bool,
    /// Why the row is off, which its tooltip says.
    why: Option<TitleWords>,
    weight: RowWeight,
    /// The state of a row that shows one, `None` for a plain command.
    checked: Option<Checked>,
}

/// How heavy a row's label reads. A spelling suggestion reads bold, so the
/// corrections stand apart from the verbs below them (`CHROME-634`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowWeight {
    /// The weight of every command row.
    Regular,
    /// A suggestion for the word under the pointer.
    Strong,
}

impl MenuItem {
    /// The command the row invokes.
    #[must_use]
    pub const fn command(&self) -> StaticKey<Commands> {
        self.command
    }

    /// The label the row shows, read from the command's description.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// The icon the row leads with, if it carries one (`CHROME-353`).
    #[must_use]
    pub const fn icon(&self) -> Option<icondata::Icon> {
        self.icon
    }

    /// Whether the row runs its command, or shows disabled (`CHROME-358`).
    #[must_use]
    pub const fn availability(&self) -> crate::Availability {
        if self.disabled {
            crate::Availability::Disabled
        } else {
            crate::Availability::Enabled
        }
    }

    /// How heavy the label reads.
    #[must_use]
    pub const fn weight(&self) -> RowWeight {
        self.weight
    }

    /// The state the row shows, if it shows one.
    #[must_use]
    pub const fn checked(&self) -> Option<Checked> {
        self.checked
    }

    /// The chip the row ends on, if it shows one: a chord, a two-step
    /// chord or a slash word (`CHROME-353`, `CHROME-574`).
    #[must_use]
    pub const fn shortcut(&self) -> Option<Chip> {
        self.shortcut
    }
}

impl MenuEntry {
    /// The entry for `command`, labelled in `locale` from its description.
    /// No icon and no chip until a builder below adds one.
    #[must_use]
    pub fn command(command: &Command, locale: &Locale) -> Self {
        Self::Item(MenuItem {
            command: command.id,
            label: command.title.pick(locale).into_string(),
            icon: None,
            glyph: None,
            shortcut: None,
            disabled: false,
            why: None,
            weight: RowWeight::Regular,
            checked: None,
        })
    }

    /// The row of one spelling suggestion: `command` runs it, and the row
    /// reads `word`, in bold. The word is a correction of the document's
    /// text, never a label, so a row takes a label of its own here alone
    /// (`UI-THREAD-036`, `CHROME-634`).
    #[must_use]
    pub fn suggestion(
        command: &Command,
        word: &ambre_core::Validated<ambre_client_core::SpellWord>,
    ) -> Self {
        Self::Item(MenuItem {
            command: command.id,
            label: word.as_str().to_owned(),
            icon: None,
            glyph: None,
            shortcut: None,
            disabled: false,
            why: None,
            weight: RowWeight::Strong,
            checked: None,
        })
    }

    /// The entry for `command`, as [`MenuEntry::command`] makes it, with the
    /// chip of the command as its trailing chip. The chip is its first
    /// chord, else its two-step chord, else its slash word (`CHROME-353`,
    /// `CHROME-574`).
    /// A command with none of the three shows none.
    #[must_use]
    pub fn command_chorded(command: &Command, locale: &Locale) -> Self {
        let entry = Self::command(command, locale);
        match command.chip() {
            Some(chip) => entry.shortcut(chip),
            None => entry,
        }
    }

    /// Name an `Item` by the title that counts the selection, when its
    /// command has one (no-op on a separator).
    #[must_use]
    pub fn counted(mut self, counted: ambre_commands::CountedTitle<'_>) -> Self {
        if let Self::Item(item) = &mut self
            && let Some(title) = counted(item.command)
        {
            item.label = title.into_string();
        }
        self
    }

    /// Attach a leading icon to an `Item` (no-op on a separator). The icon
    /// is the one the application resolves from the command's icon handle.
    #[must_use]
    pub fn icon(mut self, icon: icondata::Icon) -> Self {
        if let Self::Item(item) = &mut self {
            item.icon = Some(icon);
        }
        self
    }

    /// Show `glyph` in place of the label of an `Item`, whose name stays the
    /// label (no-op on a separator).
    #[must_use]
    pub fn glyph(mut self, glyph: &str) -> Self {
        if let Self::Item(item) = &mut self {
            item.glyph = Some(glyph.to_owned());
        }
        self
    }

    /// The items of `entries` side by side, after `caption`. An entry that is
    /// no item is left out.
    #[must_use]
    pub fn row(caption: &'static str, entries: Vec<Self>) -> Self {
        let items = entries
            .into_iter()
            .filter_map(|entry| match entry {
                Self::Item(item) => Some(item),
                Self::Row(_) | Self::Separator | Self::Note(_) => None,
            })
            .collect();
        Self::Row(ItemRow { caption, items })
    }

    /// The items a key reaches in this entry.
    fn reached(&self) -> &[MenuItem] {
        match self {
            Self::Item(item) => std::slice::from_ref(item),
            Self::Row(row) => &row.items,
            Self::Separator | Self::Note(_) => &[],
        }
    }

    /// The items the keyboard reaches in this entry, to change.
    fn reached_mut(&mut self) -> &mut [MenuItem] {
        match self {
            Self::Item(item) => std::slice::from_mut(item),
            Self::Row(row) => &mut row.items,
            Self::Separator | Self::Note(_) => &mut [],
        }
    }

    /// Attach a trailing keybinding chip to an `Item` (no-op on a separator).
    /// A menu-bar row shows its accelerator (`toile-menus`), and a
    /// context-menu row stays chip-less.
    #[must_use]
    pub fn shortcut(mut self, binding: impl Into<Chip>) -> Self {
        if let Self::Item(item) = &mut self {
            item.shortcut = Some(binding.into());
        }
        self
    }

    /// Mark an `Item` inert: it renders with `aria-disabled`, fires no command
    /// and answers no keyboard selection (`UNDO-006`). No-op on a separator.
    #[must_use]
    pub fn disabled(mut self) -> Self {
        if let Self::Item(item) = &mut self {
            item.disabled = true;
        }
        self
    }

    /// Show the state of what an `Item` sets, as `aria-checked` and a tint
    /// (no-op on a separator).
    #[must_use]
    pub fn checked(mut self, checked: Checked) -> Self {
        if let Self::Item(item) = &mut self {
            item.checked = Some(checked);
        }
        self
    }

    /// A group separator.
    pub const fn separator() -> Self {
        Self::Separator
    }

    /// The note the menu ends on (`CHROME-355`).
    pub const fn note(note: MenuNote) -> Self {
        Self::Note(note)
    }
}

/// Context menu opened at a viewport point. `pos` is `Some(point)` to open,
/// `None` to close; the component flips it back to `None` on Escape, selection
/// and click-outside.
#[component]
pub fn ContextMenu(
    pos: RwSignal<Option<Point<Px<Css>>>>,
    /// The menu rows, reactive so the launcher can swap a cell-scoped layout for
    /// a header-scoped one between right-clicks (`trame-context-menu`).
    #[prop(into)]
    entries: Signal<Vec<MenuEntry>>,
    on_command: Callback<StaticKey<Commands>>,
    /// The title of the selection, which the menu shows at its head as a
    /// sheet on a phone (`CHROME-359`). With none, the sheet has no head.
    #[prop(optional_no_strip)]
    title: Option<Signal<String>>,
    /// The count of the selection, shown after the title on a phone.
    #[prop(optional_no_strip)]
    count: Option<Signal<String>>,
) -> impl IntoView {
    let access = crate::PageAccess::here();
    let menu_ref = NodeRef::<html::Ul>::new();
    let focused = RwSignal::new(0usize);
    let menu_at = RwSignal::new(Point::default());

    // The menu takes the focus, so it gives it back to what held it before it
    // opened (`CHROME-027`). Created before the effect that moves the focus in,
    // so the opener is read first. A focus moved elsewhere while the menu
    // was open is the user's, and stays.
    let opener = std::rc::Rc::new(std::cell::RefCell::new(None::<web_sys::HtmlElement>));
    Effect::new(move |was_open: Option<bool>| {
        let open = pos.with(Option::is_some);
        let doc = web_sys::window().and_then(|w| w.document());
        let active = doc.as_ref().and_then(web_sys::Document::active_element);
        let in_menu = |el: &web_sys::Element| {
            menu_ref
                .get_untracked()
                .is_some_and(|menu| menu.contains(Some(el)))
        };
        match (was_open.unwrap_or(false), open) {
            (false, true) => {
                *opener.borrow_mut() = active
                    .filter(|el| !in_menu(el))
                    .and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok());
            }
            (true, false) => {
                let left_on_page = active.is_none_or(|el| {
                    in_menu(&el)
                        || doc
                            .as_ref()
                            .and_then(|d| d.body())
                            .is_some_and(|b| *b == el)
                });
                if let Some(el) = opener.borrow_mut().take()
                    && left_on_page
                    && el.is_connected()
                {
                    let _ = el.focus();
                }
            }
            _ => {}
        }
        open
    });

    // On open: reset highlight, then place at the click point and flip if the
    // menu would overflow the viewport (measured after it renders).
    Effect::new(move |_| {
        let Some(at) = pos.get() else { return };
        focused.set(0);
        let mut placed = at;
        if let Some(menu) = menu_ref.get()
            && let Some(win) = web_sys::window()
        {
            let rect = menu.get_bounding_client_rect();
            let vw = win
                .inner_width()
                .ok()
                .and_then(|v| v.as_f64())
                .unwrap_or(rect.width());
            let vh = win
                .inner_height()
                .ok()
                .and_then(|v| v.as_f64())
                .unwrap_or(rect.height());
            // The DOM measures in f64 CSS px; a menu is placed in f32 ones.
            let css = |v: f64| Px::<Css>::new(v as f32);
            let size = Vector::new(css(rect.width()), css(rect.height()));
            placed = place_menu(at, size, Point::new(css(vw), css(vh)));
        }
        menu_at.set(placed);
    });

    // Close on any pointerdown outside the menu. A document-level capture
    // listener (rather than a full-viewport backdrop) lets the click reach
    // whatever is underneath. A right-click on the canvas reaches the canvas, so
    // it re-selects the cell (pointerdown) and reopens the menu at the new point
    // (contextmenu). A backdrop would have swallowed both -- the menu moved but
    // the selection stayed on the old cell. Registered once per mount; it no-ops
    // while closed or unmounted, and ignores clicks inside the menu.
    // Without a document, there is no outside to click: the menu still closes
    // on Escape and on a command.
    if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
        let cb =
            Closure::<dyn FnMut(web_sys::PointerEvent)>::new(move |e: web_sys::PointerEvent| {
                // The listener outlives the menu: a menu bar unmounts its
                // menu on each presentation, and `pos` is disposed then.
                if pos.try_get_untracked().flatten().is_none() {
                    return;
                }
                // A click inside the menu is the item handlers' business; ignore it.
                if let (Some(menu), Some(target)) = (menu_ref.get_untracked(), e.target())
                    && let Ok(node) = target.dyn_into::<web_sys::Node>()
                    && menu.contains(Some(&node))
                {
                    return;
                }
                pos.set(None);
            });
        let _ = doc.add_event_listener_with_callback_and_bool(
            "pointerdown",
            cb.as_ref().unchecked_ref(),
            true,
        );
        cb.forget();
    }

    // Move DOM focus to the highlighted item (roving tabindex).
    Effect::new(move |_| {
        if pos.get().is_none() {
            return;
        }
        let idx = focused.get();
        if let Some(menu) = menu_ref.get()
            && let Ok(Some(el)) = menu.query_selector(&format!("[data-idx=\"{idx}\"]"))
            && let Ok(h) = el.dyn_into::<web_sys::HtmlElement>()
        {
            let _ = h.focus();
        }
    });

    move || {
        pos.get()?;

        // Only items are focusable. The parallel vectors below skip a
        // separator, so the keys and the roving `data-idx` index the items, not
        // the raw rows.
        let mut rows = readable(entries.get(), access);
        for item in rows.iter_mut().flat_map(MenuEntry::reached_mut) {
            if let Some(why) = access.why_off(item.command) {
                item.disabled = true;
                item.why = Some(why);
            }
        }
        if rows.is_empty() {
            return None;
        }
        let items = || rows.iter().flat_map(MenuEntry::reached);
        // The command of each item, and whether it is inert: Enter and Space
        // refuse a disabled row as a click does (`UNDO-006`).
        let cmds: Vec<(StaticKey<Commands>, bool)> =
            items().map(|item| (item.command, item.disabled)).collect();
        // Lowercased first chars for first-letter typeahead (WAI-ARIA menu pattern).
        let initials: Vec<char> = items()
            .map(|item| crate::menu::initial(&item.label))
            .collect();

        // The shared key map decides; this menu keeps its own focus index
        // because its items are commands, not clickable DOM handlers.
        let on_keydown = move |ev: web_sys::KeyboardEvent| {
            let at = focused.get_untracked();
            match crate::menu::event_menu_key(&ev, Pos::from_usize(at), &initials) {
                MenuKey::Focus(i) => {
                    ev.prevent_default();
                    focused.set(i.to_usize());
                }
                MenuKey::Dismiss => pos.set(None),
                MenuKey::Choose(i) => {
                    let i = i.to_usize();
                    ev.prevent_default();
                    match cmds.get(i) {
                        Some((_, true)) => return,
                        Some(&(cmd, false)) => on_command.run(cmd),
                        None => {}
                    }
                    pos.set(None);
                }
                MenuKey::Pass => {}
            }
        };

        // Render rows in order. A separator is a non-interactive divider; an item
        // carries the next focusable index (`data-idx`), used by the roving
        // tabindex and typeahead above.
        let mut focus_idx = 0usize;
        let lead = Lead::of(&rows);
        let mut item_view = |item: MenuItem| {
            let i = focus_idx;
            focus_idx += 1;
            item_row(item, i, lead, focused, pos, on_command)
        };
        let items = rows
            .into_iter()
            .map(|e| match e {
                MenuEntry::Separator => view! {
                    <li class="ambre-ctx-sep" role="separator"></li>
                }
                .into_any(),
                MenuEntry::Note(note) => view! {
                    <li class="ambre-ctx-note" role="presentation">{note.words()}</li>
                }
                .into_any(),
                MenuEntry::Row(ItemRow { caption, items }) => {
                    let items = items.into_iter().map(&mut item_view).collect_view();
                    view! {
                        <li class="ambre-ctx-row" role="none">
                            <span class="ambre-ctx-label" aria-hidden="true">{caption}</span>
                            <ul role="group" aria-label=caption>{items}</ul>
                        </li>
                    }
                    .into_any()
                }
                MenuEntry::Item(item) => item_view(item),
            })
            .collect_view();

        // The head of the sheet a phone shows: a grab bar, the title and
        // the count of the selection, and a close button. The stylesheet
        // hides it on a desktop, where the menu floats (`CHROME-359`).
        let head = title.map(|title| {
            let close = ambre_commands::tr!("Close");
            view! {
                <li class="ambre-ctx-sheet-head" role="presentation">
                    <span class="ambre-ctx-sheet-grab" aria-hidden="true"></span>
                    <span class="ambre-ctx-sheet-title">
                        <b>{move || title.get()}</b>
                        {count.map(|count| view! { <span class="ambre-ctx-sheet-count">{move || count.get()}</span> })}
                    </span>
                    <button
                        type="button"
                        class="ambre-ctx-sheet-close"
                        aria-label=close
                        title=close
                        on:click=move |_| pos.set(None)
                    >
                        <Icon icon=icondata::LuX />
                    </button>
                </li>
            }
        });

        Some(view! {
            <div class="ambre-ctx-scrim" aria-hidden="true"></div>
            <ul
                node_ref=menu_ref
                class="ambre-ctx-menu"
                role="menu"
                aria-orientation="vertical"
                aria-label=ambre_commands::tr!("Context menu")
                tabindex="-1"
                style:left=move || format!("{}px", menu_at.get().x.get())
                style:top=move || format!("{}px", menu_at.get().y.get())
                on:keydown=on_keydown
            >
                {head}
                {items}
            </ul>
        })
    }
}

/// What a row with no icon starts with.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lead {
    /// No row of the menu has an icon, so each name starts at the edge.
    Name,
    /// An empty place, so its name lines up with the rows that have an icon.
    EmptyIcon,
}

impl Lead {
    fn of(rows: &[MenuEntry]) -> Self {
        let has_icon =
            |row: &MenuEntry| matches!(row, MenuEntry::Item(item) if item.icon.is_some());
        if rows.iter().any(has_icon) {
            Self::EmptyIcon
        } else {
            Self::Name
        }
    }
}

/// One item of the menu, at the index `i` of the focus order.
fn item_row(
    item: MenuItem,
    i: usize,
    lead: Lead,
    focused: RwSignal<usize>,
    pos: RwSignal<Option<Point<Px<Css>>>>,
    on_command: Callback<StaticKey<Commands>>,
) -> AnyView {
    let MenuItem {
        command,
        label,
        icon,
        glyph,
        shortcut,
        disabled,
        why,
        weight,
        checked,
    } = item;
    let name = glyph.is_some().then(|| label.clone());
    let tip = why
        .map(|why| ambre_commands::shown(&why).to_owned())
        .or_else(|| name.clone());
    view! {
        <li
            class="ambre-ctx-item"
            class:ambre-ctx-disabled=disabled
            class:ambre-ctx-strong=weight == RowWeight::Strong
            role=if checked.is_some() { "menuitemcheckbox" } else { "menuitem" }
            aria-checked=checked.map(Checked::aria)
            aria-disabled=disabled.then_some("true")
            aria-label=name
            title=tip
            tabindex="-1"
            data-idx=i.to_string()
            on:click=move |_| {
                if disabled {
                    return;
                }
                on_command.run(command);
                pos.set(None);
            }
            // `mousemove`, not `mouseenter`: Firefox fires the latter when a
            // menu opens under a pointer at rest. That took the focus off the
            // first entry of a menu opened from the keyboard.
            on:mousemove=move |_| {
                if focused.get_untracked() != i {
                    focused.set(i);
                }
            }
        >
            {(glyph.is_none() && (icon.is_some() || lead == Lead::EmptyIcon)).then(|| view! {
                <span class="ambre-ctx-icon">{icon.map(|icon| view! { <Icon icon=icon /> })}</span>
            })}
            <span class="ambre-ctx-label">{glyph.unwrap_or(label)}</span>
            {shortcut.map(|kb| view! { <span class="ambre-ctx-kbd"><Kbd binding=kb /></span> })}
        </li>
    }
    .into_any()
}

/// The rows of `entries` the page offers now (`CHROME-696`). A reader gets
/// each command that changes no document. A separator, a note and a disabled
/// row stay out: the few rows left need none.
fn readable(entries: Vec<MenuEntry>, access: crate::PageAccess) -> Vec<MenuEntry> {
    if access.writing() == crate::Writing::Allowed {
        return entries;
    }
    entries
        .into_iter()
        .filter(|entry| {
            matches!(entry, MenuEntry::Item(item) if !item.disabled && access.offers(item.command))
        })
        .collect()
}

/// Place a menu of extent `size` opened at click point `at`, in a viewport
/// whose far corner is `viewport`. Each axis that would overflow is flipped,
/// so the menu stays visible.
///
/// Pure geometry (no DOM). The `Effect` above reads the real rect/viewport from
/// `web-sys` and delegates the decision here, so it is host-testable. The
/// `cfg(wasm32)` boundary stays at the DOM read. On the flipped axis the menu is
/// anchored at `point - size`, clamped to `0`. A menu taller/wider than the
/// viewport pins to the top/left edge rather than going off-screen.
pub(crate) fn place_menu(
    at: Point<Px<Css>>,
    size: Vector<Px<Css>>,
    viewport: Point<Px<Css>>,
) -> Point<Px<Css>> {
    let far = at + size;
    let back = at - size;
    Point::new(
        if far.x > viewport.x {
            back.x.max(Px::<Css>::ZERO)
        } else {
            at.x
        },
        if far.y > viewport.y {
            back.y.max(Px::<Css>::ZERO)
        } else {
            at.y
        },
    )
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "context_menu_tests.rs"]
mod tests;
