//! The boundaries, one row each: what a part of the workspace must not reach,
//! and the files a boundary leaves open.

use super::*;

pub(super) const BOUNDS: &[Bound] = &[
    Bound {
        rows: "ARCH-005",
        what: "a network call outside the Sync worker",
        reads: Reads::AllCode,
        closed: |f| {
            f.starts_with("crates/")
                && !NETWORK_CRATES.iter().any(|c| f.starts_with(c))
                && !NETWORK_EXCEPTIONS.contains(&f)
        },
        reaches: |r| {
            TRANSPORT_CRATES.contains(&r.krate.as_str())
                || NETWORK_TYPES.iter().any(|t| r.named(t))
                || (r.owner.as_deref() == Some("WebSocket") && r.name.starts_with("new"))
                || r.name.starts_with("fetch_with_")
                || r.name == "send_beacon"
        },
    },
    Bound {
        rows: "UI-THREAD-052",
        what: "a tab opened outside the host's openers",
        reads: Reads::AllCode,
        closed: |f| f.starts_with("crates/") && !TAB_OPENERS.contains(&f),
        reaches: |r| {
            r.krate == "web_sys"
                && r.owner.as_deref() == Some("Window")
                && r.name.starts_with("open")
        },
    },
    Bound {
        rows: "UI-THREAD-052",
        what: "an application sends the page to an address",
        reads: Reads::AllCode,
        closed: |f| application_source(f).is_some(),
        reaches: |r| {
            r.krate == "web_sys"
                && r.owner.as_deref() == Some("Location")
                && NAVIGATIONS.contains(&r.name.as_str())
        },
    },
    Bound {
        rows: "ARCH-001, ARCH-011",
        what: "a worker spawned outside the launcher's spawner",
        reads: Reads::ShippedCode,
        closed: |f| {
            f.starts_with("crates/")
                && f != WORKER_SPAWNER
                && !f.starts_with("crates/ambre-server/")
        },
        reaches: |r| r.owner.as_deref() == Some("Worker") && r.name.starts_with("new"),
    },
    Bound {
        rows: "ARCH-011",
        what: "a worker that two tabs would share",
        reads: Reads::ShippedCode,
        closed: |f| f.starts_with("crates/") && f != PUSH_WORKER,
        reaches: |r| {
            r.named_by(|n| n.starts_with("SharedWorker") || n.starts_with("ServiceWorker"))
                || r.name == "service_worker"
        },
    },
    Bound {
        rows: "ARCH-011, ARCH-145",
        what: "the push file reaches a worker beyond its registration",
        reads: Reads::ShippedCode,
        closed: |f| f == PUSH_WORKER,
        reaches: |r| {
            r.named_by(|n| n.starts_with("SharedWorker") || n == "ServiceWorker")
                || r.owner.as_deref() == Some("ServiceWorkerContainer")
                    && !SERVICE_WORKER_CALLS.contains(&r.name.as_str())
        },
    },
    Bound {
        rows: "SYNC-054, SYNC-060",
        what: "the Sync worker reaches browser storage",
        reads: Reads::AllCode,
        closed: |f| f.starts_with("crates/ambre-sync/") && f != KEPT_SESSION,
        reaches: browser_storage,
    },
    Bound {
        rows: "SYNC-060",
        what: "the kept session reaches browser storage other than its database",
        reads: Reads::AllCode,
        closed: |f| f == KEPT_SESSION,
        reaches: |r| browser_storage(r) && !browser_database(r),
    },
    Bound {
        rows: "UI-THREAD-004",
        what: "a persistence path the rule does not name",
        reads: Reads::ShippedCode,
        closed: |f| {
            f.starts_with("crates/")
                && !NON_CLIENT_CRATES.iter().any(|c| f.starts_with(c))
                && !STORAGE_OWNERS.contains(&f)
        },
        reaches: browser_storage,
    },
    Bound {
        rows: "UI-THREAD-005",
        what: "outside the shared graphics subset",
        reads: Reads::AllCode,
        closed: |f| f.starts_with("crates/"),
        reaches: compute,
    },
    Bound {
        rows: "UI-THREAD-058",
        what: "a page element draws",
        reads: Reads::ShippedCode,
        closed: |f| ui_thread(f) && !DRAWING_OWNERS.iter().any(|o| f.starts_with(o)),
        reaches: drawing,
    },
    Bound {
        rows: "UI-THREAD-002",
        what: "the UI thread waits",
        reads: Reads::ShippedCode,
        closed: ui_thread,
        reaches: blocking,
    },
    Bound {
        rows: "ambre-spec-trame-import-export.md section 3",
        what: "the UI thread converts a file",
        reads: Reads::ShippedCode,
        closed: ui_thread,
        reaches: |r| r.krate == "csv",
    },
    Bound {
        rows: "UI-THREAD-001",
        what: "a canvas point read off the host",
        reads: Reads::ShippedCode,
        closed: |f| ui_thread(f) && !POINTER_OWNERS.iter().any(|o| f.starts_with(o)),
        reaches: |r| {
            r.krate == "web_sys"
                && ["offset_x", "offset_y", "layer_x", "layer_y"].contains(&r.name.as_str())
        },
    },
    Bound {
        rows: "UI-THREAD-001",
        what: "an interface component hit-tests content",
        reads: Reads::ShippedCode,
        closed: |f| {
            ui_thread(f)
                && interface(f)
                && !POINTER_OWNERS
                    .first()
                    .is_some_and(|host| f.starts_with(host))
        },
        reaches: |r| {
            (matches!(r.kind, DefKind::Fn | DefKind::AssocFn)
                && HIT_NAMES.contains(&r.name.as_str()))
                || r.named("HitTest")
        },
    },
    Bound {
        rows: "CANVAS-090",
        what: "a text layout built outside `ambre_draw::text_builder`",
        reads: Reads::AllCode,
        closed: |f| f.starts_with("crates/") && f != TEXT_BUILDER,
        reaches: |r| {
            r.krate == "parley"
                && matches!(r.kind, DefKind::AssocFn)
                && LAYOUT_BUILDERS.contains(&r.name.as_str())
        },
    },
    Bound {
        rows: "CANVAS-060",
        what: "the renderer holds a colour of its own",
        reads: Reads::ShippedCode,
        closed: |f| f.starts_with(RENDERER),
        reaches: colour,
    },
    Bound {
        rows: "KINETIC-001",
        what: "a drag step built away from the board's pointer",
        reads: Reads::ShippedCode,
        closed: |f| f.starts_with("crates/") && f != KINETIC_MODEL && f != DRAG_CALLER,
        reaches: |r| r.owner.as_deref() == Some("ScrollStep") && r.name == "dragged",
    },
    Bound {
        rows: "KINETIC-001",
        what: "the grid panned outside its accumulator",
        reads: Reads::ShippedCode,
        closed: |f| f.starts_with("crates/ambre-trame/") && f != GRID_SCROLL,
        reaches: |r| matches!(r.kind, DefKind::AssocFn) && r.name == "scroll_by",
    },
    Bound {
        rows: "CANVAS-028",
        what: "the PDF back end outside the Logic thread",
        reads: Reads::AllCode,
        closed: |f| {
            // The converter module runs on the Logic thread too: the Logic
            // thread instantiates it and calls it synchronously.
            f.starts_with("crates/")
                && !f.starts_with("crates/ambre-pdf/")
                && !f.starts_with("crates/ambre-convert/")
                && !f.contains("/src/logic/")
        },
        reaches: |r| {
            ["krilla", "ambre_pdf"].contains(&r.krate.as_str()) || r.named("KrillaSurface")
        },
    },
    Bound {
        rows: "CANVAS-031, CANVAS-043",
        what: "reads the display density outside density.rs",
        reads: Reads::AllCode,
        closed: |f| f.starts_with("crates/") && f != DENSITY,
        reaches: |r| r.name == "device_pixel_ratio",
    },
    Bound {
        rows: "ARCH-018",
        what: "the launcher names application logic",
        // A test of the launcher holds two applications side by side, which
        // is integration. `murmure_regions.rs` checks that a Murmure style
        // takes the chord of Prose for its mark.
        reads: Reads::ShippedCode,
        closed: |f| f.starts_with("crates/ambre-app/src/"),
        reaches: |r| {
            let message = r.variant() && r.owner.as_deref().is_some_and(|o| app_message(o, false));
            let app_crate = APPLICATIONS
                .iter()
                .any(|app| r.krate == format!("ambre_{}", app.to_lowercase()));
            // The table of an application and its file entries are
            // declarations the shell reads whole, never one command id
            // (`CHROME-296`). So is the list of the commands the palette tags
            // with no region (`ARCH-155`).
            let command_id = app_crate
                && matches!(r.kind, DefKind::Const)
                && !matches!(r.name.as_str(), "COMMANDS" | "FILE_MENU" | "UNTAGGED")
                && r.modules.iter().any(|m| m == "commands" || m == "chrome");
            message || command_id
        },
    },
    Bound {
        rows: "ARCH-121",
        what: "the Logic runtime names Murmure outside its content sums and its dispatch",
        // A channel spans several documents, so Murmure keeps its runtime in
        // its crate. The Logic runtime declares the sums and routes to it,
        // and holds none of its logic. Its tests drive Murmure through the
        // dispatch, so they read Murmure's events.
        reads: Reads::ShippedCode,
        closed: |f| f.starts_with("crates/ambre-logic/src/") && !LOGIC_ROUTES.contains(&f),
        // The content sums declare the two envelopes of the Logic runtime as
        // aliases over Murmure's plane. A line that names one reaches Murmure
        // through `app.rs`, which is open.
        reaches: |r| {
            r.krate == "ambre_murmure" && !r.via.iter().any(|f| LOGIC_ROUTES.contains(&f.as_str()))
        },
    },
    Bound {
        rows: "BUS-021",
        what: "the worker names an application message",
        reads: Reads::ShippedCode,
        closed: |f| f.starts_with("crates/ambre-sync/"),
        reaches: |r| {
            // The `murmure` module of `ambre_bus::app` holds the channel types
            // of the service plane, which the worker reads by design.
            // A module on the way is no item: the item at its end is read.
            (r.krate == "ambre_bus"
                && !matches!(r.kind, DefKind::Mod)
                && r.modules.iter().any(|m| m == "app")
                && !r.modules.iter().any(|m| m == "murmure"))
                || r.named_by(|n| n == "LogicCommand" || n == "UiEvent" || app_message(n, true))
        },
    },
    Bound {
        rows: "ARCH-072",
        what: "the switchboard's decisions name the browser",
        reads: Reads::ShippedCode,
        closed: |f| f == SWITCHBOARD,
        reaches: |r| BROWSER_CRATES.iter().any(|c| r.krate.starts_with(c)),
    },
    Bound {
        rows: "ARCH-072",
        what: "the switchboard reads a clock, not the instant it is given",
        reads: Reads::ShippedCode,
        closed: |f| f == SWITCHBOARD,
        reaches: clock,
    },
    Bound {
        rows: "UI-THREAD-020",
        what: "a message names a CRDT handle",
        reads: Reads::ShippedCode,
        closed: |f| MESSAGES.iter().any(|m| f.starts_with(m)),
        reaches: crdt,
    },
    Bound {
        rows: "UI-THREAD-020, UI-THREAD-051",
        what: "the UI thread holds the document",
        reads: Reads::ShippedCode,
        closed: ui_thread,
        // A tree node's identifier is an address, not the document. A module
        // on the way is no item: the item at its end is read. An engine state
        // is any type of the workspace that holds the document.
        reaches: |r| (crdt(r) && !matches!(r.kind, DefKind::Mod) && !address(r)) || r.document,
    },
    Bound {
        rows: "BUS-010",
        what: "a command handler sends on a queue",
        reads: Reads::ShippedCode,
        closed: engine_logic,
        reaches: |r| {
            (r.krate == "ambre_bus" && r.modules.iter().any(|m| m == "conduit"))
                || ["Sender", "WorkerSender", "Outbox"]
                    .iter()
                    .any(|n| r.named(n))
                || r.name == "try_send"
                || r.name.starts_with("send_to_")
        },
    },
    Bound {
        rows: "BUS-035, BUS-037",
        what: "the launcher writes past its outbox",
        reads: Reads::ShippedCode,
        closed: |f| f.starts_with("crates/ambre-app/src/") && f != SHELL_OUTBOX,
        reaches: |r| {
            r.krate == "ambre_bus"
                && ((r.owner.as_deref() == Some("Port")
                    && ["embedded", "direct"].contains(&r.name.as_str()))
                    || (r.owner.as_deref() == Some("Lane")
                        && ["new", "with_capacity"].contains(&r.name.as_str())))
        },
    },
    Bound {
        rows: "FIXTURE-032",
        what: "a generator reads besides its seed",
        reads: Reads::ShippedCode,
        closed: generator_module,
        reaches: |r| {
            ["std", "core", "alloc"].contains(&r.krate.as_str())
                && r.modules.iter().any(|m| HOST_MODULES.contains(&m.as_str()))
        },
    },
];
