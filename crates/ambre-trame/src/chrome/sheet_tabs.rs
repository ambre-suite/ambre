// ambre-trame/src/chrome/sheet_tabs.rs
// ============================================================================
// The sheet-tab strip (`trame-sheets`), as DOM Leptos chrome.
//
// Migrated off the canvas. Tabs, the trailing "+" add button, in-place rename,
// the per-tab `{ Rename, Delete, Hide, Show }` context menu and drag-reorder are now plain
// DOM. They therefore share the chrome's hover tokens and accessibility for free.
// The canvas era hand-painted all of this and hand-routed every pointer event.
//
// The component is purely presentational. It emits intents through callbacks, and
// the launcher maps them onto `TrameCommand`s (ActivateSheet / CreateSheet /
// RenameSheet / DeleteSheet / SetSheetVisibility / MoveSheet). The sheet list,
// the hidden sheets and the active id are fed as
// signals, mirrored from `TrameEvent::SheetList`.
// ============================================================================

use crate::message::{SheetName, SheetTab, SheetVisibility, TabStrip};
use ambre_chrome::Show;
use ambre_core::id::{Id, Sheet};
use ambre_core::index::Pos;
use leptos::prelude::*;
use leptos::web_sys;

/// Reorder intent emitted on drop: move sheet `id` so it lands at `to_index`.
#[derive(Clone, Debug, PartialEq)]
pub struct ReorderSheet {
    pub id: Id<Sheet>,
    pub to_index: Pos<TabStrip>,
}

/// The sheet-tab strip. `sheets` is in display order, `hidden` the sheets the
/// strip leaves out, `active` the active sheet id; all three mirror
/// `TrameEvent::SheetList`. Each user action is surfaced through its callback;
/// the launcher owns the `TrameCommand` mapping.
#[component]
pub fn SheetTabs(
    sheets: RwSignal<Vec<SheetTab>>,
    hidden: RwSignal<Vec<SheetTab>>,
    active: RwSignal<Id<Sheet>>,
    on_activate: Callback<Id<Sheet>>,
    on_create: Callback<()>,
    on_rename: Callback<(Id<Sheet>, SheetName)>,
    on_delete: Callback<Id<Sheet>>,
    on_visibility: Callback<(Id<Sheet>, SheetVisibility)>,
    on_reorder: Callback<ReorderSheet>,
) -> impl IntoView {
    // A reader goes from sheet to sheet and changes none (`CHROME-696`).
    let access = ambre_chrome::PageAccess::here();
    let writes = move || access.writing() == ambre_chrome::Writing::Allowed;
    // Id of the tab being renamed in place, or `None`.
    let renaming = RwSignal::new(None::<Id<Sheet>>);
    // Open per-tab context menu: `(sheet_id, client_x, client_y)`, or `None`.
    let menu = RwSignal::new(None::<(Id<Sheet>, f64, f64)>);
    // Id of the tab currently being dragged, or `None`.
    let dragging = RwSignal::new(None::<Id<Sheet>>);
    // Index a drop would land on (the tab currently hovered during a drag).
    let drop_idx = RwSignal::new(None::<Pos<TabStrip>>);

    // Dismiss the context menu on any outside pointer-down.
    let menu_handle = window_event_listener(leptos::ev::pointerdown, move |_| {
        if menu.get_untracked().is_some() {
            menu.set(None);
        }
    });
    on_cleanup(move || menu_handle.remove());

    // Begin an in-place rename of `id`, closing any open menu first.
    let start_rename = move |id: Id<Sheet>| {
        menu.set(None);
        if !untrack(writes) {
            return;
        }
        renaming.set(Some(id));
    };

    // The tab list, rebuilt when `sheets` changes. Per-tab `active`/`dragging`/
    // `drop` reactivity is handled by inner closures, so an active-sheet switch
    // or a drag does not rebuild the list.
    let tabs = move || {
        sheets
            .get()
            .into_iter()
            .enumerate()
            .map(|(index, SheetTab { id, name })| {
                let index = Pos::<TabStrip>::from_usize(index);
                let is_active = {
                    let id = id.clone();
                    move || active.with(|a| *a == id)
                };
                let is_renaming = {
                    let id = id.clone();
                    move || renaming.with(|r| r.as_ref() == Some(&id))
                };
                let is_dragging = {
                    let id = id.clone();
                    move || dragging.with(|d| d.as_ref() == Some(&id))
                };
                let is_drop = move || drop_idx.get() == Some(index);

                let click_id = id.clone();
                let dbl_id = id.clone();
                let ctx_id = id.clone();
                let drag_id = id.clone();
                let rename_id = id.clone();
                let blur_id = id.clone();
                let init_name = name.clone();

                view! {
                    <Show
                        when=is_renaming.clone()
                        fallback={
                            let name = name.clone();
                            let is_active = is_active.clone();
                            let is_dragging = is_dragging.clone();
                            let click_id = click_id.clone();
                            let dbl_id = dbl_id.clone();
                            let ctx_id = ctx_id.clone();
                            let drag_id = drag_id.clone();
                            move || {
                                let click_id = click_id.clone();
                                let dbl_id = dbl_id.clone();
                                let ctx_id = ctx_id.clone();
                                let drag_id = drag_id.clone();
                                view! {
                                    <button
                                        r#type="button"
                                        class="tab"
                                        class:active=is_active.clone()
                                        class:dragging=is_dragging.clone()
                                        class:drop-before=is_drop
                                        draggable=move || if writes() { "true" } else { "false" }
                                        on:click=move |_| on_activate.run(click_id.clone())
                                        on:dblclick=move |_| start_rename(dbl_id.clone())
                                        on:contextmenu=move |ev: web_sys::MouseEvent| {
                                            ev.prevent_default();
                                            if !untrack(writes) {
                                                return;
                                            }
                                            menu.set(Some((
                                                ctx_id.clone(),
                                                ev.client_x() as f64,
                                                ev.client_y() as f64,
                                            )));
                                        }
                                        on:dragstart=move |_| dragging.set(Some(drag_id.clone()))
                                        on:dragover=move |ev: web_sys::DragEvent| {
                                            if dragging.get_untracked().is_some() {
                                                ev.prevent_default();
                                                drop_idx.set(Some(index));
                                            }
                                        }
                                        on:drop=move |ev: web_sys::DragEvent| {
                                            ev.prevent_default();
                                            if let Some(src) = dragging.get_untracked() {
                                                on_reorder.run(ReorderSheet {
                                                    id: src,
                                                    to_index: index,
                                                });
                                            }
                                            dragging.set(None);
                                            drop_idx.set(None);
                                        }
                                        on:dragend=move |_| {
                                            dragging.set(None);
                                            drop_idx.set(None);
                                        }
                                    >
                                        {name.to_string()}
                                    </button>
                                }
                            }
                        }
                    >
                        {
                            let rename_id = rename_id.clone();
                            let blur_id = blur_id.clone();
                            let init_name = init_name.to_string();
                            view! {
                                <input
                                    class="tab-rename"
                                    type="text"
                                    prop:value=init_name.clone()
                                    node_ref={
                                        let r = NodeRef::<leptos::html::Input>::new();
                                        r.on_load(|el: web_sys::HtmlInputElement| {
                                            let _ = el.focus();
                                            el.select();
                                        });
                                        r
                                    }
                                    on:keydown={
                                        let rename_id = rename_id.clone();
                                        move |ev: web_sys::KeyboardEvent| match ambre_chrome::typed_key(&ev).as_str() {
                                            // A name the rule refuses keeps the editor open,
                                            // its reason on the field (`TRAME-234`).
                                            "Enter" => match SheetName::new(&event_target_value(&ev)) {
                                                Ok(name) => {
                                                    on_rename.run((rename_id.clone(), name));
                                                    renaming.set(None);
                                                }
                                                Err(refusal) => {
                                                    let input = event_target::<web_sys::HtmlInputElement>(&ev);
                                                    input.set_title(&refusal.to_string());
                                                    let _ = input.set_attribute("aria-invalid", "true");
                                                }
                                            },
                                            "Escape" => renaming.set(None),
                                            _ => {}
                                        }
                                    }
                                    // Leaving the field with a refused name drops the edit.
                                    on:blur=move |ev| {
                                        if let Ok(name) = SheetName::new(&event_target_value(&ev)) {
                                            on_rename.run((blur_id.clone(), name));
                                        }
                                        renaming.set(None);
                                    }
                                />
                            }
                        }
                    </Show>
                }
            })
            .collect_view()
    };

    // The per-tab context menu, anchored at the click point. It takes the focus
    // when it opens and answers the shared menu keys (`CHROME-026`).
    let menu_ref = NodeRef::<leptos::html::Ul>::new();
    Effect::new(move |_| {
        if let Some(list) = menu_ref.get() {
            ambre_chrome::focus_first_item(&list);
        }
    });
    let context_menu = move || {
        menu.get().map(|(id, x, y)| {
            let (left, top) = (format!("{x}px"), format!("{y}px"));
            let id_rename = id.clone();
            let id_delete = id.clone();
            let id_hide = id.clone();
            // One entry per hidden sheet, by its name (`TRAME-UI-215`).
            let shows = hidden
                .get()
                .into_iter()
                .map(|SheetTab { id, name }| {
                    view! {
                        <li role="none">
                            <button
                                r#type="button"
                                role="menuitem"
                                tabindex="-1"
                                class="ambre-tab-show"
                                on:click=move |_| {
                                    menu.set(None);
                                    on_visibility.run((id.clone(), SheetVisibility::Shown));
                                }
                            >
                                {ambre_commands::trf!("Show {name}", name = name)}
                            </button>
                        </li>
                    }
                })
                .collect_view();
            view! {
                <ul
                    class="ambre-tab-menu"
                    role="menu"
                    style:position="fixed"
                    style:left=left
                    style:top=top
                    style:z-index="60"
                    node_ref=menu_ref
                    on:keydown=move |ev| {
                        if let Some(list) = menu_ref.get_untracked() {
                            ambre_chrome::on_menu_keydown(&ev, &list, || menu.set(None));
                        }
                    }
                >
                    <li role="none">
                        <button
                            r#type="button"
                            role="menuitem"
                            tabindex="-1"
                            on:click=move |_| start_rename(id_rename.clone())
                        >
                            {ambre_commands::tr!("Rename")}
                        </button>
                    </li>
                    <li role="none">
                        <button
                            r#type="button"
                            role="menuitem"
                            tabindex="-1"
                            on:click=move |_| {
                                menu.set(None);
                                on_delete.run(id_delete.clone());
                            }
                        >
                            {ambre_commands::tr!("Delete")}
                        </button>
                    </li>
                    <li role="none">
                        <button
                            r#type="button"
                            role="menuitem"
                            tabindex="-1"
                            class="ambre-tab-hide"
                            on:click=move |_| {
                                menu.set(None);
                                on_visibility.run((id_hide.clone(), SheetVisibility::Hidden));
                            }
                        >
                            {ambre_commands::tr!("Hide")}
                        </button>
                    </li>
                    {shows}
                </ul>
            }
        })
    };

    view! {
        {tabs}
        <ambre_chrome::WriterOnly>
        <button
            r#type="button"
            class="tab-add"
            title=ambre_commands::tr!("Add sheet")
            aria-label=ambre_commands::tr!("Add sheet")
            on:click=move |_| on_create.run(())
        >
            <leptos_icons::Icon icon=icondata::LuPlus />
        </button>
        </ambre_chrome::WriterOnly>
        {context_menu}
    }
}
