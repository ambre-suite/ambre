//! The root view of the shell and its clipboard commands.

// layout-exception: `AppRoot` is one component function of about a thousand
// lines. Its closures share the signals it creates, so no move splits it.

use super::super::super::*;
use super::super::prose_status::ProseFigures;
use super::gone::{gone_card, refused_card, trash_card};
use super::murmure_shell::MurmureShell;
use super::phone::{PhoneSurfaces, phone_surfaces};
#[cfg(test)]
use super::shell_header::HeaderTitle;
#[cfg(test)]
use super::shell_header::expiry_chip;
use super::shell_header::shell_rows;
use super::shell_header::{ShellHeader, rename_document, sheet_lead};
use super::shell_reach::{ShellReach, shell_row_sink, toggle_theme};
use super::tables::{
    creation_bar, creation_bar_with, history_reach, palette_command, palette_icon, palette_shell,
    palette_table, palette_untagged,
};
use crate::people_form_state::{BareName, Place};
use ambre_bus::DocType;
use ambre_chrome::commands::{ClipboardWrite, PasteForm};
use ambre_chrome::{Show, WriterOnly};
use ambre_core::{Commands, StaticKey};

/// Perform the half of a followed link that leaves the board (`TOILE-065`,
/// `TOILE-114`). An address opens in a fresh tab with `noopener,noreferrer`, so
/// the page can neither reach back into this window nor learn where it came
/// from. The board itself never fetches it (`TOILE-110`). A document opens the
/// same way the launcher opens one, reloading only when the target's render kind
/// differs from the booted one.
fn follow_shell_nav(
    nav: toile_chrome::ShellNav,
    navigate: &impl Fn(&str, leptos_router::NavigateOptions),
    booted: ambre_bus::DocType,
) {
    match nav {
        toile_chrome::ShellNav::Url(url) => crate::host::open_address(&url),
        toile_chrome::ShellNav::Document {
            document_id,
            doc_type,
        } => {
            let path = crate::route::doc_path(doc_type, document_id);
            if crate::route::needs_reload(doc_type, booted) {
                if let Some(window) = web_sys::window() {
                    let _ = window.location().set_href(&path);
                }
            } else {
                navigate(&path, Default::default());
            }
        }
    }
}

/// The single root view, rendered inside `<Router>` so it can read the client
/// route. Renders the persistent chrome + canvas and overlays the landing on the
/// `/` route. The document binding (open/close, canvas swap, rAF gate) is driven
/// OUTSIDE this tree by the per-frame route poll (see `pre_frame` in `main`).
/// The canvas handle is `!Send`, and the `<Router>` subtree must be Send.
#[component]
#[expect(
    clippy::expect_used,
    reason = "`mount_shell` provides the wiring before it mounts the root"
)]
pub(crate) fn AppRoot() -> impl IntoView {
    let Wiring {
        to_logic,
        theme_ctl,
        account_settings,
        toile_toggles,
        trame_toggles,
        trame_dropped,
        style_state,
        toasts,
        username,
        docs,
        members,
        dev_mode,
        current_doc,
        filter_popover,
        filter_values,
        booted,
        prose_figures,
        prose_zoom,
        prose_signals,
        formula_ref,
        selection_ref,
        range_bar,
        sheet_setup,
        formula_text,
        formula_action,
        live_edit,
        tofu_prompt,
        tofu_confirm,
        opened_file,
        keys,
        people,
        invite_link,
        me,
        peers,
        gate,
        home,
        sel_stats,
        trame_locale,
        sel_stats_toile,
        present_toile,
        presenter_slide,
        presenter_notes,
        broadcasting_toile,
        live_start_toile,
        following_toile,
        presenter_peer_toile,
        perf_snap,
        zoom,
        grid_look,
        board_zoom,
        ctx_scope,
        filter_active,
        toile_ctx_scope,
        toile_active_tool,
        toile_cursor,
        toile_style_model,
        toile_panel_edits,
        toile_board,
        toile_float_bar,
        shell_cover,
        toile_comments,
        toile_deck,
        toile_dropped_file,
        toile_placed_embed,
        toile_set_link,
        toile_followed_link,
        sort_dialog,
        chrome_status,
        sheets,
        active_sheet,
        commands,
        toile_dialogs,
        trame_relay,
        toile_relay,
        murmure_relay,
    } = use_context::<Wiring>().expect("Wiring provided by mount_shell");

    super::super::unsaved::follow(chrome_status, toasts, commands.access);
    // Each surface below reads what the role of the user allows
    // (`CHROME-696`). A new document starts from the role this page knows.
    provide_context(commands.access);
    {
        let to_logic = to_logic.clone();
        Effect::new(move |_| {
            let known = current_doc
                .get()
                .map(|document_id| to_logic.writing(document_id));
            commands
                .role
                .set(known.unwrap_or(ambre_chrome::Writing::Allowed));
        });
    }
    // The page of an open version reads only, whoever opens it.
    let versions = commands.versions;
    let shows_version = Memo::new(move |_| versions.with(|state| state.view().is_some()));
    Effect::new(move |_| {
        let writing = if shows_version.get() {
            ambre_chrome::Writing::ReadOnly
        } else {
            commands.role.get()
        };
        commands.access.set(writing);
        prose_signals.writing.set(writing);
    });
    // The Logic thread drops the versions of a document that closes, and a
    // card in place of the document leaves nothing to read.
    Effect::new(move |last: Option<Option<Id<Document>>>| {
        let here = current_doc.get();
        if last.is_some_and(|last| last != here) {
            versions.update(|state| {
                state.update(crate::version_history_form_state::Msg::Left);
            });
        }
        here
    });
    let history_of = super::super::version_history::History {
        state: versions,
        tell: Callback::new({
            let path = StoredValue::new_local(commands.clone());
            move |msg| path.with_value(|path| path.tell_versions(msg))
        }),
        role: commands.role.into(),
        members,
    };
    let card = Memo::new(move |_| {
        chrome_status.with(|status| status.shows()) == crate::chrome_status::Shows::Card
    });
    Effect::new(move |_| {
        if card.get() {
            history_of
                .tell
                .run(crate::version_history_form_state::Msg::Closed);
        }
    });
    let open_versions = Callback::new(move |()| {
        history_of
            .tell
            .run(crate::version_history_form_state::Msg::Opened);
    });
    let versions_open = Signal::derive(move || {
        let listing = versions.with(crate::version_history_form_state::State::open);
        <ambre_chrome::Openness as ambre_core::Flag>::from_bool(
            listing == crate::version_history_form_state::Listing::Open,
        )
    });

    // The title field of a header draws the name of the document, which the
    // shell alone knows.
    let name = Memo::new(move |_| {
        let here = current_doc.get()?;
        docs.with(|docs| docs.iter().find(|d| d.document_id == here)?.name.clone())
    });
    Effect::new(move |_| prose_signals.name.set(name.get()));
    // The title of a file names a document that has no name.
    Effect::new({
        let to_logic = to_logic.clone();
        move |_| {
            let Some(title) = prose_signals.file_title.get() else {
                return;
            };
            prose_signals.file_title.set(None);
            if let Some(here) = current_doc
                .get_untracked()
                .filter(|_| name.with_untracked(Option::is_none))
            {
                rename_document(&to_logic, docs, here, title);
            }
        }
    });

    // The reactive client route, used only to show/hide the landing overlay.
    let location = use_location();
    let is_landing = move || {
        matches!(
            route::parse(&location.pathname.get()),
            route::Route::Landing
        )
    };

    // The loading screen rises in the turn the address changes, before the
    // route poll binds the engine to it (`CHROME-672`).
    let loads = move || {
        let routed = route::parse(&location.pathname.get()).document();
        chrome_status
            .get()
            .loads(routed.map(|(_, id)| id), current_doc.get())
    };

    // Theme toggle drives only the button glyph; `theme_ctl` (canvas) and the
    // document `data-theme` (CSS custom properties) are the real switches.
    let theme_sig = RwSignal::new(theme_ctl.get());
    // A theme of the account another device chose moves the switches first;
    // the glyph then reads them again (`SETTINGS-012`).
    {
        let theme_ctl = theme_ctl.clone();
        Effect::new(move |_| {
            account_settings.track();
            theme_sig.set(theme_ctl.get());
        });
    }
    // The kind of the view this page booted, fixed per page load.
    let boot_is_toile = booted == DocType::Toile;
    let boot_is_prose = booted == DocType::Prose;
    let boot_is_murmure = booted == DocType::Murmure;
    let boot_is_trame = booted == DocType::Trame;

    // About modal. Every `Dialog` suspends the canvas rAF through the
    // `ModalHold` the shell provides, so no modal here wires the loop.
    let about_open = RwSignal::new(ambre_chrome::Openness::Closed);
    let settings_open = RwSignal::new(ambre_chrome::Openness::Closed);

    // The dialog of the members. A document opens it from Share, a space of
    // Murmure from its switcher.
    let share_open = RwSignal::new(ambre_chrome::Openness::Closed);
    let place = Signal::derive(move || {
        if boot_is_murmure {
            murmure_relay.people.get().map(Place::Space)
        } else {
            current_doc.get().map(Place::Document)
        }
    });
    Effect::new(move |_| {
        if murmure_relay.people.with(Option::is_some) {
            share_open.set(ambre_chrome::Openness::Open);
        }
    });

    // A departure asks its question in one dialog, whatever the page. The share
    // dialog of a document sends it here, and so do the menus of Murmure.
    let departures = super::super::Departures::new(home, toasts, to_logic.clone());
    let leave_document = Callback::new(move |()| {
        let Some(Place::Document(here)) = place.get_untracked() else {
            return;
        };
        share_open.set(ambre_chrome::Openness::Closed);
        docs.with_untracked(|docs| {
            let held = docs.iter().find(|d| d.document_id == here);
            let name = held.and_then(|d| d.name.as_ref());
            departures.leave_document(here, name, me.get_untracked());
        });
    });
    Effect::new(move |_| {
        if let Some(parting) = murmure_relay.parting.get() {
            murmure_relay.parting.set(None);
            departures.part(parting, me.get_untracked());
        }
    });

    // The dialog is modal, so it would cover the card in place of a document
    // and its button (`CHROME-749`).
    let shows = Memo::new(move |_| chrome_status.with(|status| status.shows()));
    Effect::new(move |_| {
        if shows.get() == crate::chrome_status::Shows::Card {
            share_open.set(ambre_chrome::Openness::Closed);
        }
    });

    // Follow the outbound half of a link the board handed back (`toile-links`).
    // The board decided; this only performs, which is why nothing here reads a
    // target or writes one.
    {
        let navigate = leptos_router::hooks::use_navigate();
        Effect::new(move |_| {
            let Some(nav) = toile_followed_link.get() else {
                return;
            };
            toile_followed_link.set(None);
            follow_shell_nav(nav, &navigate, booted);
        });
    }
    // A Prose link followed with the modifier leaves through the same shell
    // path (`PROSE-UI-071`): the page hands the target over and never opens it.
    if boot_is_prose {
        let navigate = leptos_router::hooks::use_navigate();
        Effect::new(move |_| {
            let Some(url) = prose_signals.followed.get() else {
                return;
            };
            prose_signals.followed.set(None);
            follow_shell_nav(toile_chrome::ShellNav::Url(url), &navigate, booted);
        });
        // The link cursor over a link's text, the text cursor elsewhere
        // (`PROSE-UI-153`), and the copy cursor while a format is copied.
        Effect::new(move |_| {
            use ambre_prose::ui::annotate::PageCursor;
            let cursor = match prose_signals.cursor.get() {
                PageCursor::Link => "pointer",
                PageCursor::CopyFormat => "copy",
                PageCursor::ColumnEdge => "col-resize",
                PageCursor::Text => "text",
            };
            if let Some(doc) = web_sys::window().and_then(|w| w.document())
                && let Some(el) = doc.get_element_by_id(
                    ambre_core::StaticKey::<ambre_core::Canvases>::CONTENT.as_str(),
                )
                && let Some(html) = el.dyn_ref::<web_sys::HtmlElement>()
            {
                let _ = html.style().set_property("cursor", cursor);
            }
        });
    }

    // Canvas right-click -> context menu (the launcher owns the listener since
    // the canvas is created by the AppShell).
    let ctx_menu = RwSignal::new(None::<ambre_core::Point<ambre_core::Px<ambre_core::Css>>>);
    // A Murmure right-click off any message opens nothing. Its menu holds
    // the actions of the message under the pointer (the Murmure message list
    // spec). The view names it before the browser's menu event.
    install_canvas_context_menu(
        ctx_menu,
        Signal::derive(move || {
            (boot_is_toile && present_toile.get().is_presenting())
                || (boot_is_murmure && murmure_relay.target.with(Option::is_none))
        }),
        // A long press or a key names the point of the menu itself.
        Signal::derive(move || {
            (boot_is_murmure
                && murmure_relay
                    .target
                    .with(|t| t.as_ref().is_some_and(|t| t.pressed.is_some())))
                || (boot_is_toile && toile_ctx_scope.with(|s| s.keyed.is_some()))
                || (boot_is_prose && prose_signals.menu.with(Option::is_some))
                || (boot_is_trame && ctx_scope.with(|s| s.keyed.is_some()))
        }),
    );
    if boot_is_prose {
        // A key opens the page menu at the caret, which the view names in its
        // canvas (`prose-clipboard`). The point lives as long as its menu.
        Effect::new(move |_| {
            if let Some(at) = prose_signals.menu.get() {
                ctx_menu.set(Some(
                    at.on_page(prose_signals.canvas_origin.get_untracked()),
                ));
            }
        });
        Effect::new(move |_| {
            if ctx_menu.with(Option::is_none) && prose_signals.menu.with_untracked(Option::is_some)
            {
                prose_signals.menu.set(None);
                prose_signals
                    .menu_kind
                    .set(ambre_prose::chrome::MenuKind::Page);
            }
        });
    }
    if boot_is_toile {
        // A key opens the board's menu at the point the view named in its
        // canvas (`toile-menus`), and the point lives as long as its menu.
        Effect::new(move |_| {
            let Some(at) = toile_ctx_scope.with(|s| s.keyed) else {
                return;
            };
            // The view names the point in its canvas, and the menu needs the
            // client's.
            if let Some(canvas) = leptos::prelude::document()
                .get_element_by_id(ambre_core::StaticKey::<ambre_core::Canvases>::CONTENT.as_str())
            {
                let rect = canvas.get_bounding_client_rect();
                let origin = ambre_core::Point::new(
                    ambre_core::Px::<ambre_core::Css>::new(rect.left() as f32),
                    ambre_core::Px::<ambre_core::Css>::new(rect.top() as f32),
                );
                ctx_menu.set(Some(at.on_page(origin)));
            }
        });
        Effect::new(move |_| {
            let mut scope = toile_ctx_scope.get_untracked();
            if ctx_menu.with(Option::is_none) && scope.keyed.is_some() {
                scope.keyed = None;
                toile_ctx_scope.set(scope);
            }
        });
    }
    if boot_is_trame {
        // A key opens the grid menu at the point the view named in its canvas
        // (`trame-context-menu`), and the point lives as long as its menu.
        Effect::new(move |_| {
            let Some(at) = ctx_scope.with(|s| s.keyed) else {
                return;
            };
            if let Some(canvas) = leptos::prelude::document()
                .get_element_by_id(ambre_core::StaticKey::<ambre_core::Canvases>::CONTENT.as_str())
            {
                let rect = canvas.get_bounding_client_rect();
                let origin = ambre_core::Point::new(
                    ambre_core::Px::<ambre_core::Css>::new(rect.left() as f32),
                    ambre_core::Px::<ambre_core::Css>::new(rect.top() as f32),
                );
                ctx_menu.set(Some(at.on_page(origin)));
            }
        });
        Effect::new(move |_| {
            let mut scope = ctx_scope.get_untracked();
            if ctx_menu.with(Option::is_none) && scope.keyed.is_some() {
                scope.keyed = None;
                ctx_scope.set(scope);
            }
        });
    }
    if boot_is_murmure {
        // A long press opens the same menu where the finger held, and a key
        // below the focused row. The view names that point in its canvas, and
        // the menu needs the client's.
        Effect::new(move |_| {
            let Some((target, pressed)) = murmure_relay
                .target
                .with(|t| t.as_ref().and_then(|t| Some((t.canvas, t.pressed?))))
            else {
                return;
            };
            if let Some(canvas) = leptos::prelude::document().get_element_by_id(target.as_str()) {
                let rect = canvas.get_bounding_client_rect();
                let origin = ambre_core::Point::new(
                    ambre_core::Px::<ambre_core::Css>::new(rect.left() as f32),
                    ambre_core::Px::<ambre_core::Css>::new(rect.top() as f32),
                );
                ctx_menu.set(Some(pressed.on_page(origin)));
            }
        });
        // The target lives as long as its menu: once it closes, a palette
        // run of an action finds no message to act on.
        Effect::new(move |_| {
            if ctx_menu.with(Option::is_none) {
                murmure_relay.target.set(None);
            }
        });
    }
    // A file dropped on a board reaches the importer at the point it landed on
    // (`toile-import-export`). Same reason the listener lives here: the canvas
    // belongs to the AppShell, not to the view that paints into it.
    if boot_is_toile {
        install_board_file_drop(toile_dropped_file, toasts);
    }
    // A file dropped on a channel uploads for its draft
    // (`ambre-spec-murmure-attachments.md`).
    if boot_is_murmure {
        crate::platform::install_murmure_file_drop(murmure_relay);
    }
    if boot_is_prose {
        crate::shell::prose_file_drop::install_page_file_drop(commands.clone(), prose_signals);
    }
    if boot_is_trame {
        crate::shell::trame_file_drop::install_sheet_file_drop(commands.clone(), trame_dropped);
    }
    crate::shell::file_drop::install_file_drop_guard();

    // Toile cursor feedback (toile-tools): reflect the active tool on the
    // canvas element as a CSS cursor. That is crosshair while a creation
    // tool is armed, grab for Hand, arrow for Select. A pure function of the
    // shared active-tool signal, applied here in the chrome -- it never
    // touches the canvas render pass. Mounted only for a Toile board.
    if boot_is_toile {
        Effect::new(move |_| {
            // A position-dependent override wins: a directional resize or grab
            // cursor over a selection edge or corner, or during a transform.
            // Otherwise the cursor is the pure function of the active tool.
            let cursor = toile_cursor
                .get()
                .unwrap_or_else(|| ambre_toile::ui::palette::cursor_css(toile_active_tool.get()));
            if let Some(doc) = web_sys::window().and_then(|w| w.document())
                && let Some(el) = doc.get_element_by_id(
                    ambre_core::StaticKey::<ambre_core::Canvases>::CONTENT.as_str(),
                )
                && let Some(html) = el.dyn_ref::<web_sys::HtmlElement>()
            {
                let _ = html.style().set_property("cursor", cursor.as_str());
            }
        });
    }

    // Every trigger shares one command path: toolbar, selection bar, context
    // menu, palette. The booted application's handler says what an id means,
    // and the shell performs the answer (`ARCH-018`). `Callback` is
    // `Copy`, so it is handed to each app-chrome component below.
    let palette_open = commands.palette_open;
    let seal_open = commands.seal_open;
    let seal_refusal = commands.seal_refusal;
    let on_command = Callback::new({
        let commands = commands.clone();
        move |id: StaticKey<Commands>| commands.run(id)
    });
    // The entries the booted application adds to the palette: the channels
    // of a Murmure page, none for the others.
    let murmure = commands.handler.murmure();
    let palette_entries = Signal::derive(move || {
        murmure
            .map(|h| h.relay.palette_entries().get())
            .unwrap_or_default()
    });
    let on_palette_entry = Callback::new(move |key: ambre_chrome::PaletteKey| {
        if let Some(h) = murmure {
            h.choose(key);
        }
    });
    // The rows of the shell the palette lists after the table (`CHROME-008`).
    let on_shell_row = shell_row_sink(ShellReach {
        theme_ctl: theme_ctl.clone(),
        theme_sig,
        to_logic: to_logic.clone(),
        toasts,
        settings_open,
        home: Callback::new({
            let navigate = leptos_router::hooks::use_navigate();
            move |()| navigate("/", Default::default())
        }),
        versions: open_versions,
    });

    let find = commands.find();

    // A panel's intent becomes its application's command in that application's
    // crate (`ARCH-018`). The shell only sends it to the routed document.
    let trame = {
        let commands = commands.clone();
        move |intent: trame_chrome::TrameIntent| commands.send(trame_relay.command(intent))
    };
    let toile = {
        let commands = commands.clone();
        move |intent: toile_chrome::ToileIntent| {
            if let Some(command) = toile_relay.command(intent) {
                commands.send(command);
            }
        }
    };
    use toile_chrome::ToileIntent;
    use trame_chrome::TrameIntent;
    let on_style = Callback::new({
        let trame = trame.clone();
        move |patch| trame(TrameIntent::Style(patch))
    });
    let on_size = Callback::new({
        let trame = trame.clone();
        move |size| trame(TrameIntent::Size(size))
    });
    let on_link = Callback::new({
        let trame = trame.clone();
        move |link| trame(TrameIntent::Link(link))
    });
    let on_filter_apply = Callback::new({
        let trame = trame.clone();
        move |kind| trame(TrameIntent::Filter(kind))
    });
    // "Only for me" opens a view of the sheet the popover stands on,
    // and writes nothing.
    let on_filter_own = Callback::new({
        let trame = trame.clone();
        move |criterion| {
            trame(TrameIntent::FilterOwn(
                active_sheet.get_untracked(),
                criterion,
            ))
        }
    });
    // A pick in the dropdown of a list cell writes its value on the shared
    // command path (`trame-cell-editing`).
    let on_cell_pick = Callback::new({
        let commands = commands.clone();
        move |command| commands.send(command)
    });
    let on_sort_apply = Callback::new({
        let trame = trame.clone();
        move |req| trame(TrameIntent::Sort(req))
    });
    let on_present_intent = Callback::new({
        let toile = toile.clone();
        move |intent| toile(ToileIntent::Present(intent))
    });
    let on_sheet_activate = Callback::new({
        let trame = trame.clone();
        move |id| trame(TrameIntent::ActivateSheet(id))
    });
    let on_sheet_create = Callback::new({
        let trame = trame.clone();
        move |()| trame(TrameIntent::CreateSheet)
    });
    let on_sheet_rename = Callback::new({
        let trame = trame.clone();
        move |(id, name)| trame(TrameIntent::RenameSheet(id, name))
    });
    let on_sheet_delete = Callback::new({
        let trame = trame.clone();
        move |id| trame(TrameIntent::DeleteSheet(id))
    });
    let on_sheet_visibility = Callback::new({
        let trame = trame.clone();
        move |(id, visibility)| trame(TrameIntent::SetSheetVisibility(id, visibility))
    });
    let on_sheet_reorder = Callback::new(move |req| trame(TrameIntent::ReorderSheet(req)));

    // The menu layout follows the right-click scope the view published
    // (`trame-context-menu`). A cell right-click gets the full menu, a header the
    // header-scoped one (no clipboard / merge). A Toile board builds its menu
    // from the selection scope the canvas view publishes (`toile-menus`); a Trame
    // sheet from the cell/header scope (`trame-context-menu`). Both return
    // `ambre_chrome::MenuEntry` rows, so one `<ContextMenu>` renders either.
    // The inserts of a sheet count the lines selected (`UI-THREAD-036`).
    // The Live switch of a board says its choice in its title.
    let counted_title = Callback::new(move |id| {
        toile_chrome::live_title(id, live_start_toile)
            .or_else(|| selection_ref.with(|now| now.counted_title(id)))
    });
    let access = commands.access;
    let ctx_entries = Memo::new(move |_| {
        if boot_is_toile {
            toile_chrome::context_entries_for(&toile_ctx_scope.get(), access.writing())
        } else if boot_is_prose {
            ambre_prose::chrome::page_entries(prose_signals)
        } else if boot_is_murmure {
            murmure_relay.menu_entries().get()
        } else {
            let scope = ctx_scope.get();
            trame_chrome::context_entries_for(
                scope.scope,
                filter_active.get(),
                scope.link,
                scope.merged,
                &|id| counted_title.run(id),
            )
        }
    });

    // Per-slot sender clones. Each slot's children is a `Fn`, so it captures its
    // own clone and re-clones inside the handler rather than moving the sender
    // out. Moving it out would make the children `FnOnce`.
    let people_send = Callback::new({
        let tx = to_logic.clone();
        move |command| tx.send(command)
    });
    // In dev mode a bare username names the account the dev login makes.
    let bare_name = Signal::derive(move || {
        if dev_mode.get().is_some_and(landing::SignInMode::is_dev) {
            BareName::DevAccount
        } else {
            BareName::Address
        }
    });
    // The theme entry of the avatar menu of the home, as the header's.
    let home_theme = {
        let theme_ctl = StoredValue::new_local(theme_ctl.clone());
        let to_logic = StoredValue::new_local(to_logic.clone());
        Callback::new(move |()| {
            theme_ctl.with_value(|ctl| {
                to_logic.with_value(|outbox| toggle_theme(ctl, theme_sig, outbox, toasts));
            });
        })
    };
    let landing_signals = LandingSignals {
        docs,
        username,
        dev_mode,
        booted,
        toasts,
        opened_file,
        keys,
        gate,
        home: crate::home::HomeWiring {
            state: home,
            murmure: murmure_relay,
            me,
            members,
            theme: theme_sig,
            on_theme: home_theme,
            settings_open,
            about_open,
            table: palette_table(booted),
        },
    };
    let landing_tx = to_logic.clone();
    let card_tx = StoredValue::new_local(to_logic.clone());
    // The toast of a copy opens it in place, once this router stands.
    home.opener.set_value(Some(Callback::new({
        let navigate = leptos_router::hooks::use_navigate();
        move |(kind, id)| landing::open_document(&navigate, kind, id, booted)
    })));

    // The context panel of a document page: one frame for Prose, Trame and
    // Toile, its view state kept on this device (`ambre-spec-shell.md`
    // section 2). Murmure lays out no context panel.
    let panel_prefs = (!boot_is_murmure)
        .then(|| super::super::panel::panel_prefs(booted, account_settings, to_logic.clone()));
    // The ruler of this user follows the account, and boots from the word
    // this device kept (`features/ambre-spec-prose-ruler.md section 3`).
    if boot_is_prose {
        super::super::prose_status::bind_ruler(
            prose_signals.ruler_shown,
            account_settings,
            to_logic.clone(),
        );
        // The formatting marks follow the account the same way
        // (`features/ambre-spec-prose-formatting-marks.md section 3`).
        super::super::prose_status::bind_marks(
            prose_signals.formatting_marks,
            account_settings,
            to_logic.clone(),
        );
        super::super::prose_status::bind_signs(
            prose_signals.last_signs,
            account_settings,
            to_logic.clone(),
        );
    }
    // The snap of this user follows the account, and boots from the word
    // this device kept (`SETTINGS-069`).
    if boot_is_toile {
        super::super::toile_snap::bind_snap(toile_board, account_settings, to_logic.clone());
    }
    // Whether the document holds a selection, as each application publishes
    // it. A lone cell of a sheet is the cursor, not a selection, as the
    // mockup's panel names it (`CHROME-268`).
    let selection = Signal::derive(move || {
        let held = if boot_is_prose {
            prose_signals.toolbar.with(|bar| bar.anchor.is_some())
        } else if boot_is_trame {
            return trame_chrome::selection_held(selection_ref, trame_relay.data);
        } else if boot_is_toile {
            sel_stats_toile.with(|sel| sel.is_some_and(|s| s.selected().get() > 0))
        } else {
            false
        };
        if held {
            ambre_chrome::Selection::Held
        } else {
            ambre_chrome::Selection::Empty
        }
    });
    let properties = panel_prefs.map(|prefs| (selection, prefs.fold));
    let panel_content = if boot_is_toile {
        toile_chrome::toile_panel(toile_chrome::ToilePanelSignals {
            model: toile_style_model,
            scope: toile_ctx_scope,
            on_command,
            edits: toile_panel_edits,
            board: toile_board,
            deck: toile_deck,
            stats: sel_stats_toile,
            theme: theme_sig,
        })
    } else if boot_is_prose {
        ambre_prose::chrome::prose_panel(prose_signals)
    } else if boot_is_trame {
        trame_chrome::trame_panel(trame_chrome::TramePanelSignals {
            style: style_state,
            theme: theme_sig,
            on_command,
            on_style,
            on_link,
            selection: selection_ref,
            sheet: sheet_setup,
            sheets,
            active_sheet,
            on_size,
            on_rename: on_sheet_rename,
            threads: trame_relay.threads,
            on_comment: Callback::new({
                let commands = commands.clone();
                move |intent| {
                    if let Some(command) = trame_relay.comment(intent) {
                        commands.send(command);
                    }
                }
            }),
            data: trame_relay.data,
            on_data: Callback::new({
                let commands = commands.clone();
                move |command| commands.send(command)
            }),
        })
    } else {
        ambre_chrome::PanelContent::empty()
    };

    let on_chart = Callback::new({
        let commands = commands.clone();
        move |command: ambre_trame::message::TrameCommand| commands.send(command)
    });

    // On a phone the three applications hold their panel back until a
    // request opens its sheet (`CHROME-459`, `CHROME-470`). Prose keeps the
    // sheet among its signals, which its page commands read.
    let phone_sheet = if boot_is_prose {
        prose_signals.sheet
    } else {
        RwSignal::new(ambre_chrome::PhoneSheet::Closed)
    };
    let phone_surfaces = phone_surfaces(PhoneSurfaces {
        kind: booted,
        selection,
        sheet: phone_sheet,
        content: panel_content,
        on_command,
        tool: toile_active_tool,
        board: toile_style_model,
        prose: prose_signals,
        prose_zoom,
        board_zoom,
        quick: if boot_is_trame {
            Some(trame_chrome::quick_entries(style_state, trame_relay.data))
        } else if boot_is_prose {
            Some(Signal::stored(ambre_prose::chrome::quick_entries()))
        } else if boot_is_toile {
            Some(toile_chrome::quick_entries(
                toile_float_bar,
                toile_style_model,
            ))
        } else {
            None
        },
    });

    // The phone sheet of the context menu names the selection as the
    // panel does (`CHROME-359`). Murmure lays out no panel, and its menu no
    // head.
    let ctx_title = (!boot_is_murmure).then_some(panel_content.title);
    let ctx_count = (!boot_is_murmure).then_some(match boot_is_prose {
        true => ambre_prose::chrome::menu_count(prose_signals, panel_content.subtitle),
        false => panel_content.subtitle,
    });

    // Whether the header of a phone offers an undo and a redo: what the Logic
    // thread holds for the document of the page (`UNDO-006`).
    let held = move |step: fn(&ambre_prose::chrome::History) -> ambre_chrome::Availability| {
        Signal::derive(move || {
            step(&match booted {
                DocType::Toile => ambre_prose::chrome::History {
                    undo: toile_toggles.undo_enabled.get(),
                    redo: toile_toggles.redo_enabled.get(),
                },
                DocType::Trame => ambre_prose::chrome::History {
                    undo: trame_toggles.undo_enabled.get(),
                    redo: trame_toggles.redo_enabled.get(),
                },
                _ => prose_signals.history.get(),
            })
        })
    };
    let history = history_reach(booted, held(|h| h.undo), held(|h| h.redo));
    // A board's header offers Present, and a co-editor who presents live
    // by the name the member list holds.
    let presenter_name = Signal::derive(move || {
        let peer = presenter_peer_toile.get()?;
        members.with(|list| {
            list.iter()
                .find(|m| m.user_id == peer)
                .map(|m| m.display_name.as_str().to_owned())
        })
    });
    let app_actions = boot_is_toile.then(|| {
        ViewFn::from(move || {
            let on_follow = Callback::new(move |peer| {
                on_present_intent.run(toile_chrome::PresenterIntent::Follow(Some(peer)));
            });
            let name = presenter_name;
            view! {
                <toile_chrome::FollowChip
                    presenter=presenter_peer_toile
                    following=following_toile
                    present=present_toile
                    name=name
                    on_follow=on_follow
                />
                <toile_chrome::PresentSplit
                    on_command=on_command
                    live_start=live_start_toile
                    on_intent=on_present_intent
                />
            }
        })
    });
    let header = {
        let theme_ctl = theme_ctl.clone();
        let app_actions = app_actions.clone();
        let header_tx = to_logic.clone();
        move || {
            if !boot_is_murmure && shows_version.get() {
                return view! {
                    <super::super::version_history::VersionHeader history=history_of />
                }
                .into_any();
            }
            view! {
                <ShellHeader
                    theme_ctl=theme_ctl.clone()
                    to_logic=header_tx.clone()
                    theme_sig=theme_sig
                    toasts=toasts
                    chrome_status=chrome_status
                    trash=home.trash
                    current_doc=current_doc
                    share_open=share_open
                    about_open=about_open
                    settings_open=settings_open
                    username=username
                    me=me
                    peers=peers
                    members=members
                    docs=docs
                    palette=palette_command(booted)
                    table=palette_table(booted)
                    on_command=on_command
                    booted=booted
                    properties=properties
                    aside=panel_content.aside
                    history=history
                    app_actions=app_actions.clone()
                    versions=(!boot_is_murmure).then_some(open_versions)
                />
            }
            .into_any()
        }
    };
    // A Murmure page lays out its channel list, its channel and its thread
    // (the Murmure layout spec). It has no formula bar, tabs or status bar.
    let shell = if boot_is_murmure {
        let send = super::super::commands::murmure_send(to_logic.clone());
        let sidebar_open = super::super::panel::sidebar_fold(account_settings, to_logic.clone());
        let panel_side = Signal::derive(move || {
            account_settings
                .get()
                .map(|settings| settings.panel_side)
                .unwrap_or_default()
        });
        let channel_prefs = Signal::derive(move || {
            account_settings
                .with(|settings| settings.as_ref().map(|s| s.murmure_channels.clone()))
                .unwrap_or_default()
        });
        let on_setting = super::super::panel::setting_sender(to_logic.clone());
        view! {
            <MurmureShell
                relay=murmure_relay
                send=send
                on_command=on_command
                invite_link=invite_link
                cover=shell_cover
                sidebar_open=sidebar_open
                panel_side=panel_side
                channel_prefs=channel_prefs
                on_setting=on_setting
            >
                {header.clone()}
            </MurmureShell>
        }
        .into_any()
    } else {
        // The bar of an open filter view sends Leave and its menu entry on the
        // shared command path (`trame-shared-filter`).
        let on_view_data = Callback::new({
            let commands = commands.clone();
            move |command| commands.send(command)
        });
        view! {
        <AppShell rows=shell_rows(booted)>
            <Header slot>{header.clone()}</Header>
            <ContextRegion slot>
                // A board that presents shows no editing surface.
                {panel_prefs.map(|prefs| view! {
                    <Show when=move || !(boot_is_toile && present_toile.get().is_presenting())>
                        <ambre_chrome::ContextPanel
                            prefs=prefs
                            title=panel_content.title
                            subtitle=panel_content.subtitle
                            sections=panel_content.sections
                            aside=panel_content.aside
                            cover=shell_cover
                            sheet=Some(phone_sheet)
                            lead=sheet_lead()
                            covered=versions_open
                        />
                        <Show when=move || versions_open.get() == ambre_chrome::Openness::Open>
                            <super::super::version_history::VersionPanel history=history_of prefs=prefs />
                        </Show>
                    </Show>
                })}
            </ContextRegion>
            // The creation bar floats inside the content cell, so a panel
            // docked to either side covers none of it (`CHROME-153`). A board
            // that presents shows none.
            <CanvasOverlay slot>
                // The find panel, one for the three document applications
                // (`FIND-016`). A Murmure page has none.
                {find.map(|port| view! { <ambre_chrome::FindPanel port=port /> })}
                {if boot_is_toile {
                    let phone_surfaces = phone_surfaces.clone();
                    view! {
                        <toile_chrome::EditingSurfaces present=present_toile>
                            {creation_bar(booted, toile_active_tool, on_command, shell_cover)}
                            {phone_surfaces.run()}
                        </toile_chrome::EditingSurfaces>
                    }
                    .into_any()
                } else {
                    // The table entry of Prose opens the size picker.
                    let slots = if boot_is_prose {
                        std::iter::once(ambre_prose::chrome::table_entry(prose_signals))
                            .chain(ambre_prose::chrome::break_entries(on_command))
                            .chain(ambre_prose::chrome::band_entries(on_command))
                            .collect()
                    } else {
                        Vec::new()
                    };
                    view! {
                        {creation_bar_with(booted, toile_active_tool, on_command, shell_cover, slots)}
                        {phone_surfaces.run()}
                    }
                    .into_any()
                }}
            </CanvasOverlay>
            // Each application lays out its own rows (`CHROME-199`). The formula
            // bar is Trame's alone, and its sheet tabs sit in the status bar. No
            // document page lays out a command bar (`CHROME-159`, `CHROME-160`):
            // the slot stays empty, and the row is absent.
            <Toolbar slot>""</Toolbar>
            <FormulaBar slot>
                {boot_is_trame.then(|| view! {
                    <trame_chrome::NameBox
                        cell_ref=formula_ref
                        names=trame_relay.data.names
                        sheet=active_sheet
                        on_command=on_view_data
                        on_leave=Callback::new(move |()| {
                            formula_action.set(Some(ambre_trame::render::FormulaAction::Leave));
                        })
                    />
                    <trame_chrome::FormulaBar
                        content=formula_text
                        on_action=Callback::new(move |action| formula_action.set(Some(action)))
                        locale=trame_locale
                        live=live_edit
                    />
                })}
            </FormulaBar>
            // The bar of the view this reader has open, under the formula bar
            // and over the grid (`trame-shared-filter`). A phone hides the
            // formula bar outside an edit, and never this one.
            <ContentBar slot>
                {boot_is_trame.then(|| view! {
                    <trame_chrome::FilterViewBar
                        views=trame_relay.data.views
                        on_data=on_view_data
                    />
                })}
            </ContentBar>
            <StatusBar slot>
                {if boot_is_prose {
                    // The five figures of the Prose document
                    // (`PROSE-FEAT-040`), in the shared status band.
                    view! { <ProseFigures figures=prose_figures zoom=prose_zoom signals=prose_signals /> }.into_any()
                } else if boot_is_toile {
                    // Toile selection status bar: count/bounds + shared
                    // zoom & fps chips, styled identically to Trame's band.
                    view! {
                        <toile_chrome::StatusBar
                            stats=sel_stats_toile
                            perf=perf_snap
                            zoom=board_zoom
                            board=toile_board
                            on_command=on_command
                        />
                    }
                    .into_any()
                } else {
                    view! {
                        // The sheet tabs sit in the band, before the
                        // zoom (`CHROME-162`).
                        <trame_chrome::StatusBar
                            stats=sel_stats
                            zoom=zoom
                            look=grid_look
                            locale=trame_locale
                            on_command=on_command
                            tabs=move || view! {
                                <trame_chrome::SheetTabs
                                    sheets=sheets
                                    hidden=trame_relay.hidden_sheets
                                    active=active_sheet
                                    on_activate=on_sheet_activate
                                    on_create=on_sheet_create
                                    on_rename=on_sheet_rename
                                    on_delete=on_sheet_delete
                                    on_visibility=on_sheet_visibility
                                    on_reorder=on_sheet_reorder
                                />
                            }
                        />
                    }
                    .into_any()
                }}
            </StatusBar>
        </AppShell>
        }
        .into_any()
    };

    view! {
        {shell}

        <ambre_chrome::PassphraseDialog
            open=seal_open
            intent=ambre_chrome::PassphraseIntent::Seal
            weakness=seal_refusal
            on_submit=Callback::new({
                // The application wraps the passphrase in its sealed-save
                // command, and nothing else holds it (`ARCH-004`).
                let commands = commands.clone();
                move |passphrase: ambre_core::Confidential<ambre_core::Passphrase>| commands.seal(passphrase)
            })
        />

        <super::super::settings_dialog::SettingsDialog open=settings_open theme_sig=theme_sig to_logic=to_logic.clone() panel_side=panel_prefs.map(|prefs| prefs.side) account=account_settings />

        <super::super::deletion_dialog::DeletionDialog to_logic=to_logic.clone() me=me docs=docs murmure=murmure_relay />

        // A row of Export whose label ends on an ellipsis asks its options
        // here first (`CHROME-303`).
        <ambre_chrome::OptionsDialog
            ask=commands.options
            on_answer=Callback::new({
                let commands = commands.clone();
                move |command: AppCommand| commands.answer(command)
            })
        />

        <Dialog open=about_open class={StaticKey::<ambre_core::CssClasses>::new("ambre-about")}>
            <div class="ambre-about-panel">
                <h2>"Ambre"</h2>
                <p>{ambre_chrome::commands::tr!("Collaborative office suite, 100% Rust, E2EE encrypted.")}</p>
                <div class="ambre-dialog-actions">
                    <button r#type="button" on:click=move |_| about_open.set(ambre_chrome::Openness::Closed)>{ambre_chrome::commands::tr!("Close")}</button>
                </div>
            </div>
        </Dialog>

        <super::super::people::PeopleDialog
            open=share_open
            people=people
            place=place
            space_name=Callback::new(move |space| murmure_relay.space_name(space))
            me=me
            on_leave=leave_document
            on_copy=Callback::new({
                let path = StoredValue::new_local(commands.clone());
                move |()| path.with_value(|path| {
                    if let Some(here) = path.current_doc.get_untracked() {
                        path.copy(here, here);
                    }
                })
            })
            bare=bare_name
            link=invite_link
            on_close=Callback::new(move |()| murmure_relay.people.set(None))
            send=people_send
        />

        <super::super::version_history::RestoreDialog history=history_of />

        <super::super::departure::DepartureDialog
            state=home.departure
            tell=Callback::new(move |msg| departures.tell(msg))
        />

        // Toile's choosers: a web embed, a document embed and a link. The
        // launcher lends the document list it alone holds (`ARCH-018`).
        <toile_chrome::ToileChoosers
            dialogs=toile_dialogs
            docs=Signal::derive(move || {
                docs.get()
                    .into_iter()
                    .map(|d| toile_chrome::DocChoice {
                        document_id: d.document_id,
                        doc_type: d.doc_type,
                        name: d.name,
                    })
                    .collect::<Vec<_>>()
            })
            here=current_doc
            deck=toile_deck
            placed=toile_placed_embed
            set_link=toile_set_link
        />

        // Key verification (`ambre-spec-key-verification.md`): a modal for a
        // new or a changed key. The relay pins and dispatches what it confirms.
        <crate::tofu::TofuDialog prompt=tofu_prompt confirmed=tofu_confirm />

        <ContextMenu pos=ctx_menu entries=ctx_entries on_command=on_command title=ctx_title count=ctx_count />

        // Shared filter popover (`trame-shared-filter`), under the active column.
        // A reader filters for themselves alone.
        <trame_chrome::FilterPopover
            state=filter_popover
            values=filter_values
            on_apply=on_filter_apply
            on_own=on_filter_own
            on_command=on_command
        />

        <WriterOnly>
            // The dropdown of a list cell (`trame-cell-editing`), under the cell
            // on a desktop and a sheet on a phone. A pick writes its value.
            <trame_chrome::CellListPopover list=trame_relay.data.list on_data=on_cell_pick />
        </WriterOnly>

        // The command palette (`CHROME-008`): every command the booted
        // application declares, searchable, whether or not a menu shows it. One
        // overlay for both, fed by the app's own table. Murmure lists its
        // channels before its commands (the Murmure keyboard spec).
        <ambre_chrome::CommandPalette
            open=palette_open
            table=palette_table(booted)
            untagged=palette_untagged(booted)
            counted=Some(counted_title)
            icon=palette_icon(booted)
            on_command=on_command
            entries=palette_entries
            on_entry=on_palette_entry
            shell=palette_shell(booted)
            on_shell=on_shell_row
            on_find=find.map(|port| Callback::new(move |text: ambre_core::search::FindText| {
                port.open(ambre_chrome::FindMode::Find, Some(text.as_str().to_owned()));
            }))
        />
        // Toile presenter overlay panel (toile-presentation): speaker notes +
        // navigation, shown while presentation mode is active. Visibility is
        // driven by the `present_toile` signal (mirrored from PresentModeChanged);
        // the slide payload feeds the counter + notes editor.
        {boot_is_toile.then(|| view! {
            <toile_chrome::PresenterPanel
                open=present_toile
                slide=presenter_slide
                notes=presenter_notes
                broadcasting=broadcasting_toile
                show_bar=toile_deck.show_bar
                show_intent=toile_deck.show_intent
                motion=toile_deck.motion
                presenter_view=toile_deck.presenter_view
                on_intent=on_present_intent
            />
            // The presenter view, in a window of its own (toile-presentation).
            <toile_chrome::PresenterView
                state=toile_deck.presenter_view
                present=present_toile
                slide=presenter_slide
                notes=presenter_notes
                deck=toile_deck.view
                pictures=toile_deck.pictures
                on_intent=on_present_intent
                open=Callback::new(|()| crate::host::open_presenter_window())
                on_blocked=Callback::new(move |()| {
                    toasts.warning(ambre_chrome::commands::tr!(
                        "The browser blocked the presenter view. Allow pop-ups for this site, then press S."
                    ));
                })
            />
            // On a phone held upright the show is the presenter's remote.
            <toile_chrome::PresenterRemote
                present=present_toile
                slide=presenter_slide
                notes=presenter_notes
                deck=toile_deck.view
                pictures=toile_deck.pictures
                on_intent=on_present_intent
            />
            <toile_chrome::FollowAgain
                presenter=presenter_peer_toile
                following=following_toile
                present=present_toile
                broadcasting=broadcasting_toile
                name=presenter_name
                on_follow=Callback::new(move |peer| {
                    on_present_intent.run(toile_chrome::PresenterIntent::Follow(Some(peer)));
                })
            />
        })}
        // Toile content-anchored floating selection toolbar (toile-styles): follows
        // the selection as the board pans/zooms (the canvas view republishes its
        // client anchor into `toile_float_bar` each frame). Its command buttons
        // reuse the shared `on_command` path, a strict subset of the context menu.
        // The style controls (fill, text colour, font, size, bold, italic) seed from
        // the inspector `toile_style_model`. Each writes the one field it
        // changed, as the panel does.
        {boot_is_toile.then(|| view! {
            <toile_chrome::EditingSurfaces present=present_toile>
                <WriterOnly>
                    <toile_chrome::SelectionToolbar
                        bar=toile_float_bar
                        cover=shell_cover
                        sheet=phone_sheet
                        model=toile_style_model
                        on_command=on_command
                        edits=toile_panel_edits
                    />
                </WriterOnly>
            </toile_chrome::EditingSurfaces>
        })}

        // Toile comments (`toile-comments`): the board-wide thread list with the
        // one thread it shows whole, and the composer the comment tool opens
        // where the user clicked. Both hold nothing of their own
        // (`TOILE-UI-023`). They render what the canvas view read back from the
        // board, and hand every action to it as one intent.
        {boot_is_toile.then(|| view! {
            <toile_chrome::EditingSurfaces present=present_toile>
                <toile_chrome::CommentsPanel
                    state=toile_comments.panel
                    list=toile_comments.list
                    open=toile_comments.open
                    on_intent=Callback::new(move |i: toile_chrome::CommentIntent| {
                        toile_comments.intent.set(Some(i))
                    })
                />
                <WriterOnly>
                    <toile_chrome::CommentComposer
                        draft=toile_comments.draft
                        on_intent=Callback::new(move |i: toile_chrome::CommentIntent| {
                            toile_comments.intent.set(Some(i))
                        })
                    />
                </WriterOnly>
            </toile_chrome::EditingSurfaces>
        })}

        // The Trame range bar over a selection of two cells or more
        // (`CHROME-246`): the shared format bar, at the anchor the view
        // publishes.
        {boot_is_trame.then(|| view! {
            <WriterOnly>
                <trame_chrome::ChartBar
                    anchor=range_bar
                    data=trame_relay.data
                    theme=theme_sig
                    on_data=on_chart
                    on_command=on_command
                />
                <trame_chrome::RangeBar
                    anchor=range_bar
                    style=style_state
                    theme=theme_sig
                    on_command=on_command
                    on_style=on_style
                />
            </WriterOnly>
        })}

        // Prose annotations: the suggestion popover, which is DOM chrome
        // (`PROSE-UI-052`).
        {boot_is_prose.then(|| view! {
            <ambre_prose::chrome::ProseGoChip signals=prose_signals />
            <ambre_prose::chrome::ProseNoteTip signals=prose_signals />
            <ambre_prose::chrome::ProseRuler signals=prose_signals />
            <ambre_prose::chrome::ProseScrollBar signals=prose_signals />
            <ambre_prose::chrome::ProsePageLabel signals=prose_signals />
            <ambre_prose::chrome::ProseCodeNames signals=prose_signals />
            <WriterOnly>
                <ambre_prose::chrome::ProseBlockHandle signals=prose_signals />
                <ambre_prose::chrome::ProseCodeList signals=prose_signals />
                <ambre_prose::chrome::ProseSuggestionPopover signals=prose_signals />
                <ambre_prose::chrome::ProseFormatBar signals=prose_signals cover=shell_cover />
                <ambre_prose::chrome::ProseTablePicker signals=prose_signals />
                <ambre_prose::chrome::ProseRefPicker signals=prose_signals />
                <ambre_prose::chrome::ProseSignPicker signals=prose_signals />
                <ambre_prose::chrome::ProseSectionNames signals=prose_signals />
                <ambre_prose::chrome::ProseBandFrame signals=prose_signals />
                <ambre_prose::chrome::ProseContentsHint signals=prose_signals />
                <ambre_prose::chrome::ProseSlashMenu signals=prose_signals />
                <ambre_prose::chrome::ProseTextBar signals=prose_signals />
            </WriterOnly>
        })}

        // The deck panel (`toile-presentation`): the surface that adds a frame
        // to the presentation, reorders it and removes it (`TOILE-FEAT-026`).
        // It holds no order of its own. It renders the frames the canvas view
        // read back from the board, and hands each edit to it as one intent.
        {boot_is_toile.then(|| view! {
            <toile_chrome::EditingSurfaces present=present_toile>
                <WriterOnly>
                    <toile_chrome::DeckPanel
                        state=toile_deck.panel
                        view=toile_deck.view
                        on_intent=Callback::new(move |i: toile_chrome::DeckIntent| {
                            toile_deck.intent.set(Some(i))
                        })
                    />
                </WriterOnly>
            </toile_chrome::EditingSurfaces>
        })}

        // Multi-column sort dialog (`trame-sort`), from "Sort range...".
        <WriterOnly><trame_chrome::SortDialog state=sort_dialog on_apply=on_sort_apply /></WriterOnly>

        // A call of a direct message rings every page.
        <crate::shell::call_bar::RingAlert relay=murmure_relay />

        // Live-region toast host (announces transient messages politely).
        <ToastHost toasts=toasts />

        // Document-loading overlay (`-chrome.md` 2.G): covers the canvas while a
        // freshly opened document hydrates (snapshot fetch + decrypt), dismissed
        // once its view shows it (`CHROME-673`). Reuses the boot loader's spinner visual.
        // Never shown on the landing route -- `hydrating` is cleared there.
        <Show when=loads>
            <div class="ambre-doc-loading">
                <div class="spinner"></div>
                <p>{ambre_chrome::commands::tr!("Loading...")}</p>
            </div>
        </Show>

        {gone_card(docs, current_doc)}
        {trash_card(home, chrome_status, current_doc, card_tx)}
        {refused_card(docs, chrome_status, current_doc)}

        // Landing overlay, shown on `/` over the (frozen, hidden) canvas.
        <Show when=is_landing>
            {
                let landing_tx = landing_tx.clone();
                move || landing::landing_view(landing_signals, landing_tx.clone())
            }
        </Show>
    }
}

/// Copy or cut from a menu: focus the text pipe and ask the browser to fire
/// the `copy`/`cut` DOM event the host listeners service. They write every
/// format the active view offers.
pub(in crate::shell) fn exec_clipboard(write: ClipboardWrite) {
    if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
        if let Ok(Some(ta)) = doc.query_selector(".ambre-input")
            && let Some(el) = ta.dyn_ref::<web_sys::HtmlElement>()
        {
            let _ = el.focus();
        }
        let cmd = match write {
            ClipboardWrite::Copy => "copy",
            ClipboardWrite::Cut => "cut",
        };
        if let Ok(html_doc) = doc.dyn_into::<web_sys::HtmlDocument>() {
            let _ = html_doc.exec_command(cmd);
        }
    }
}

/// Paste from a menu. `execCommand("paste")` is blocked by browsers, so read
/// the OS clipboard via the async Clipboard API, allowed in this click
/// gesture. The read is decoded and handed to the host, which routes it to the
/// active view through the same ladder as Ctrl+V (`UI-THREAD-024`,
/// `UI-THREAD-025`). A `Plain` form keeps the text alone (`PROSE-UI-227`).
pub(in crate::shell) fn read_clipboard(
    paste_tx: ambre_bus::conduit::Sender<crate::host::ClipboardPaste>,
    toasts: Toasts,
    form: PasteForm,
) {
    let clipboard = web_sys::window().map(|w| w.navigator().clipboard());
    // `navigator.clipboard` is undefined outside a secure context, such as
    // http:// on a LAN IP. There the entry cannot read at all, so tell the
    // user instead of failing silently.
    let available = clipboard
        .as_ref()
        .map(|c| {
            let v: &wasm_bindgen::JsValue = c.as_ref();
            !v.is_undefined() && !v.is_null()
        })
        .unwrap_or(false);
    if let Some(clipboard) = clipboard.filter(|_| available) {
        // Call `read()` synchronously, still inside the click's user gesture:
        // Firefox shows its mandatory "paste" confirmation right away instead
        // of deferring it to the next click.
        let read_promise = clipboard.read();
        wasm_bindgen_futures::spawn_local(paste_from_clipboard(
            read_promise,
            clipboard,
            paste_tx,
            toasts,
            form,
        ));
    } else {
        toasts.warning(ambre_chrome::commands::tr!(
            "Clipboard unavailable here (needs HTTPS); use Ctrl+V to paste"
        ));
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "root_tests.rs"]
mod tests;
