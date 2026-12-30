//! The lists and the predicates each boundary reads, and the check of each
//! name a file writes.

use super::*;

/// What a resolved path reaches, as a boundary reads it.
pub struct Reached {
    /// The crate of the item, as the compiler names it: `web_sys`.
    pub krate: String,
    /// The name of the item. A crate root takes the crate name.
    pub name: String,
    /// The type, trait or enum the item belongs to: the self type of the
    /// impl of a method, the enum of a variant.
    pub owner: Option<String>,
    /// The name of each module on the path of the item.
    pub modules: Vec<String>,
    pub kind: DefKind,
    /// Whether the item is, or belongs to, a type of the workspace that
    /// holds the document: an engine state (`UI-THREAD-020`). The boundary
    /// read sets it ([`Gate::bound_check`]); [`reached`] leaves it unset.
    pub document: bool,
    /// The file, from the workspace root, of the alias of the same crate
    /// through which the line reaches the item. Empty when the line names the
    /// item itself, or reaches it through an alias of another crate. Each
    /// spelling of the path is kept, as a refusal reads it.
    pub via: Vec<String>,
}

impl Reached {
    /// Whether the item or its owner carries `name`.
    pub(super) fn named(&self, name: &str) -> bool {
        self.name == name || self.owner.as_deref() == Some(name)
    }

    /// Whether the item or its owner carries a name for which `test` holds.
    pub fn named_by(&self, test: impl Fn(&str) -> bool) -> bool {
        test(&self.name) || self.owner.as_deref().is_some_and(test)
    }

    /// Whether the item is a variant, or the constructor of one.
    pub(crate) fn variant(&self) -> bool {
        matches!(
            self.kind,
            DefKind::Variant | DefKind::Ctor(CtorOf::Variant, _)
        )
    }
}

/// Whether test code is read too. A rule over a file reads all of it; a rule
/// over the shipped code reads what a test build adds nothing to.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reads {
    AllCode,
    ShippedCode,
}

/// One boundary: what must not be reached, and where.
pub(crate) struct Bound {
    /// The rows the boundary holds, as a refusal cites them.
    pub(crate) rows: &'static str,
    /// What the refusal says the line does.
    pub(crate) what: &'static str,
    pub(crate) reads: Reads,
    /// Whether a file, from the workspace root, sits on the side that must
    /// not reach.
    pub(crate) closed: fn(&str) -> bool,
    /// Whether an item is one the closed side must not reach.
    pub(crate) reaches: fn(&Reached) -> bool,
}

/// The crates a network call may leave from. The relay and the SFU are
/// servers, and the belt is a test harness that ships nothing.
pub(super) const NETWORK_CRATES: &[&str] = &[
    "crates/ambre-sync/",
    "crates/ambre-server/",
    "crates/ambre-sfu/",
    "crates/ambre-belt/",
];

/// The two reads `UI-THREAD-004` names: the same-origin font fetch and the
/// pre-session sign-in configuration.
///
/// The call client of the UI thread holds the peer connection of a call, which carries
/// sealed chunks alone (`ARCH-005`, `CALL-001`).
pub(super) const NETWORK_EXCEPTIONS: &[&str] = &[
    "crates/ambre-canvas/src/host.rs",
    "crates/ambre-app/src/platform/browser.rs",
    "crates/ambre-app/src/call/session.rs",
];

/// The crates that open a connection, whole.
pub(super) const TRANSPORT_CRATES: &[&str] = &[
    "gloo_net",
    "reqwest",
    "tungstenite",
    "tokio_tungstenite",
    "ewebsock",
    "ws_stream_wasm",
];

/// The browser types that open a connection, whole.
pub(super) const NETWORK_TYPES: &[&str] = &["XmlHttpRequest", "EventSource", "RtcPeerConnection"];

/// The crates that reach the browser's storage, whole.
const STORAGE_CRATES: &[&str] = &["gloo_storage", "indexed_db_futures", "rexie", "idb"];

/// The names that reach the browser's storage: web storage, the cache, the
/// storage manager and the private file system.
const STORAGE_NAMES: &[&str] = &[
    "local_storage",
    "session_storage",
    "Storage",
    "indexed_db",
    "caches",
    "CacheStorage",
    "StorageManager",
    "get_directory",
];

/// The envelopes and the service family `ambre-bus` declares (`BUS-032`).
pub const BUS_ENVELOPES: &[&str] = &[
    "LogicCommand",
    "UiEvent",
    "SyncCommand",
    "LogicEvent",
    "RestCommand",
    "RestEvent",
];

/// The applications whose messages and command ids stay in their crate.
pub(super) const APPLICATIONS: &[&str] = &["Trame", "Toile", "Prose", "Murmure"];

/// The two files of the Logic runtime that may name Murmure: the content
/// sums, and the dispatch that routes to Murmure's runtime (`ARCH-121`).
pub(super) const LOGIC_ROUTES: &[&str] = &[
    "crates/ambre-logic/src/app.rs",
    "crates/ambre-logic/src/dispatch.rs",
];

/// The file that may read the display density.
pub(super) const DENSITY: &str = "crates/ambre-canvas/src/density.rs";

/// The JavaScript property of the density, read by name through `Reflect`.
pub const DENSITY_PROPERTY: &str = "devicePixelRatio";

/// The files that open a tab (`UI-THREAD-052`). The host's opener alone
/// opens an address a document holds, and every application's link reaches
/// it (`UI-THREAD-017`). The two others open what the page itself built. One
/// opens a document of the suite by its own path. The other opens a file the
/// page decrypted, as a blob of its bytes.
pub(super) const TAB_OPENERS: &[&str] = &[
    "crates/ambre-app/src/host/links.rs",
    "crates/ambre-app/src/home/row.rs",
    "crates/ambre-app/src/host/murmure.rs",
];

/// The methods of the page's location that send the page to an address.
pub(super) const NAVIGATIONS: &[&str] = &["set_href", "assign", "replace"];

/// The file that spawns the Sync worker.
pub(super) const WORKER_SPAWNER: &str = "crates/ambre-app/src/platform/browser.rs";

/// The one file that registers the service worker of a closed tab's push
/// (`ARCH-145`).
pub(super) const PUSH_WORKER: &str = "crates/ambre-app/src/push.rs";

/// What the push file may ask the service worker container: register the
/// one worker, nothing else (`ARCH-145`). No message reaches the worker.
pub(super) const SERVICE_WORKER_CALLS: &[&str] = &["register"];

/// The file where the switchboard decides (`ARCH-072`).
pub(super) const SWITCHBOARD: &str = "crates/ambre-app/src/switchboard.rs";

/// The crates of the browser and of the interface toolkit, by prefix: a
/// binding, a signal, a component, a helper (`ARCH-072`).
pub(super) const BROWSER_CRATES: &[&str] = &[
    "web_sys",
    "js_sys",
    "wasm_bindgen",
    "leptos",
    "reactive_graph",
    "reactive_stores",
    "tachys",
    "gloo",
];

/// Whether an item reads a clock. A `now` of any crate reads one, and so does
/// a clock type of the standard library or of a crate in its place
/// (`ARCH-072`).
pub(super) fn clock(r: &Reached) -> bool {
    r.name == "now"
        || (["std", "core"].contains(&r.krate.as_str())
            && r.named_by(|n| n == "SystemTime" || n == "Instant"))
        || ["web_time", "chrono", "time"].contains(&r.krate.as_str())
}

/// The message vocabulary of each application. The views read it, so a CRDT
/// handle there reaches the UI thread (`UI-THREAD-020`).
pub(super) const MESSAGES: &[&str] = &[
    "crates/ambre-trame/src/message",
    "crates/ambre-toile/src/message",
    "crates/ambre-prose/src/message",
    "crates/ambre-murmure/src/message",
];

/// The page's own crates, which run on the UI thread whole
/// (`UI-THREAD-020`).
const PAGE_CRATES: &[&str] = &[
    "crates/ambre-app/src/",
    "crates/ambre-chart-panel/src/",
    "crates/ambre-chrome/src/",
    "crates/ambre-canvas/src/",
];

/// The modules of an application crate that run on the UI thread, by their
/// name under `src/` (`UI-THREAD-020`). They hold the views, the painters
/// and the page elements. Read off the path, so a view a crate adds under one of
/// them is read without anyone naming it here.
pub const VIEW_MODULES: &[&str] = &["ui", "render", "chrome"];

/// Whether a crate, as the compiler names it, is an application crate:
/// `ambre_toile`.
pub fn application_crate(krate: &str) -> bool {
    krate
        .strip_prefix("ambre_")
        .is_some_and(|app| APPLICATIONS.iter().any(|a| a.eq_ignore_ascii_case(app)))
}

/// The path under `src/` of an application crate's source file, or `None`
/// for a file of no application.
pub fn application_source(f: &str) -> Option<&str> {
    let rest = f.strip_prefix("crates/ambre-")?;
    let (krate, rest) = rest.split_once('/')?;
    APPLICATIONS
        .iter()
        .any(|app| app.eq_ignore_ascii_case(krate))
        .then_some(rest)?
        .strip_prefix("src/")
}

/// Whether a file sits in the module `module` of an application crate:
/// `src/<module>.rs`, or a file under `src/<module>/`.
fn in_application_module(f: &str, module: &str) -> bool {
    application_source(f).is_some_and(|rest| {
        rest.strip_prefix(module)
            .is_some_and(|tail| tail == ".rs" || tail.starts_with('/'))
    })
}

/// Whether a file is an application's view, render or chrome module
/// (`UI-THREAD-020`, `UI-THREAD-051`).
pub fn view_module(f: &str) -> bool {
    VIEW_MODULES.iter().any(|m| in_application_module(f, m))
}

/// Whether an item belongs to the CRDT engine. The crate splits into
/// `loro`, `loro_internal` and `loro_common`, and a re-export names the item
/// where it is declared. `ambre_crdt` counts as the engine too. Each of its
/// items reads or writes a document, a marker type with no engine field
/// included. So a view reaches none of them (`UI-THREAD-020`).
pub fn crdt(r: &Reached) -> bool {
    r.krate.starts_with("loro") || r.krate == "ambre_crdt"
}

/// Whether a file sits in the `src/logic` directory of a crate: an engine's
/// command handlers (`BUS-010`).
pub(super) fn engine_logic(f: &str) -> bool {
    f.strip_prefix("crates/")
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(_, rest)| rest.starts_with("src/logic/"))
}

/// The launcher's one writer on the UI to Logic queue (`BUS-035`).
pub const SHELL_OUTBOX: &str = "crates/ambre-app/src/outbox.rs";

/// The corpus driver, which reads and writes the corpus by design, so the
/// one fixtures module that holds no generator (`FIXTURE-032`).
const FIXTURE_DRIVER: &str = "crates/ambre-logic/src/fixtures/driver.rs";

/// Whether a file holds a generator: each `fixtures.rs` of a crate's source,
/// the corpus driver aside. Read off the path, so a generator a new
/// application adds is read without anyone naming it here (`FIXTURE-032`).
pub fn generator_module(f: &str) -> bool {
    f.starts_with("crates/")
        && f.contains("/src/")
        && f.ends_with("/fixtures.rs")
        && f != FIXTURE_DRIVER
}

/// The modules of the standard library that read a file or the host
/// (`FIXTURE-032`).
pub(super) const HOST_MODULES: &[&str] = &["fs", "env", "process", "net"];

/// Whether `name` is the command or the event enum of an application, or of
/// the application family when `family` is set.
pub(super) fn app_message(name: &str, family: bool) -> bool {
    ["Command", "Event"].iter().any(|kind| {
        APPLICATIONS
            .iter()
            .chain(family.then_some(&"App"))
            .any(|app| name == format!("{app}{kind}"))
    })
}

/// The surface itself: the drawing crate, the host that boots it, and the
/// shell cell that holds the element (`UI-THREAD-058`).
pub(super) const DRAWING_OWNERS: &[&str] = &[
    "crates/ambre-canvas/src/",
    "crates/ambre-app/src/host/",
    "crates/ambre-chrome/src/app_shell.rs",
];

/// The two files that listen on the canvas (`UI-THREAD-001`).
pub const POINTER_OWNERS: &[&str] = &[
    "crates/ambre-app/src/host/",
    "crates/ambre-app/src/platform/browser.rs",
];

/// The interface components, which never hit-test content: the shared
/// toolkit, and the launcher outside the host (`UI-THREAD-001`). Each
/// application's chrome module is one too, read off its path
/// ([`interface`]).
const INTERFACE: &[&str] = &["crates/ambre-chrome/src/", "crates/ambre-app/src/"];

/// Whether a file is an interface component (`UI-THREAD-001`).
pub fn interface(f: &str) -> bool {
    INTERFACE.iter().any(|i| f.starts_with(i)) || in_application_module(f, "chrome")
}

/// The names that resolve a point to content: the shared trait, each view's
/// own resolver, and the camera inverse a resolver starts from
/// (`UI-THREAD-001`).
pub(super) const HIT_NAMES: &[&str] = &[
    "hit_test",
    "hit",
    "cell_at",
    "drag_cell_at",
    "element_at",
    "hit_topmost",
    "place_at",
    "marquee_hits",
    "exact_hit",
    "screen_to_doc",
    "screen_to_world",
];

/// The crates that are no client instance: the Sync worker, the relay, the
/// SFU, the browser belt and the primitive gate (`UI-THREAD-004`).
pub(super) const NON_CLIENT_CRATES: &[&str] = &[
    "crates/ambre-sync/",
    "crates/ambre-server/",
    "crates/ambre-sfu/",
    "crates/ambre-belt/",
    "crates/ambre-primitives/",
];

/// The one file of the Sync worker that reaches the browser's database: the
/// session the device keeps across a reload, sealed (`SYNC-060`, `ZK-051`).
/// Its record holds the seed and never reaches the relay (`ZK-012`).
pub const KEPT_SESSION: &str = "crates/ambre-sync/src/kept/session.rs";

/// The persistence paths `UI-THREAD-004` names: the local store, the sign-in
/// state and the site choice of a web embed.
pub(super) const STORAGE_OWNERS: &[&str] = &[
    "crates/ambre-logic/src/persistence/store.rs",
    "crates/ambre-app/src/signin.rs",
    "crates/ambre-app/src/platform/browser.rs",
    "crates/ambre-app/src/host/web_embed.rs",
];

/// The renderer, which holds no colour of its own (`CANVAS-060`).
pub(super) const RENDERER: &str = "crates/ambre-canvas/src/render/";

/// The one constructor of a text layout, which gives an emoji sequence the
/// emoji family before its base family (`CANVAS-090`).
pub(super) const TEXT_BUILDER: &str = "crates/ambre-draw/src/shaping.rs";

/// The parley builders a layout starts from (`CANVAS-090`).
pub(super) const LAYOUT_BUILDERS: &[&str] =
    &["ranged_builder", "style_run_builder", "tree_builder"];

/// The one shared kinetic model (`KINETIC-001`, `KINETIC-012`).
pub const KINETIC_MODEL: &str = "crates/ambre-draw/src/kinetic.rs";

/// The board's pointer handler, which alone builds a drag step
/// (`KINETIC-001`).
pub(super) const DRAG_CALLER: &str = "crates/ambre-toile/src/ui/view/driver.rs";

/// The accumulator of the Trame grid, which alone pans it (`KINETIC-001`).
pub const GRID_SCROLL: &str = "crates/ambre-trame/src/ui/view/scroll.rs";

/// Whether a file runs on the UI thread.
pub fn ui_thread(f: &str) -> bool {
    PAGE_CRATES.iter().any(|u| f.starts_with(u)) || view_module(f)
}

/// Whether an item reaches the browser's storage (`SYNC-054`,
/// `UI-THREAD-004`). Storage is a storage crate, web storage, the cache, the
/// storage manager, the private file system, a database or a cookie.
pub(super) fn browser_storage(r: &Reached) -> bool {
    // A module of the workspace or a type of the toolchain may share a name
    // with the browser's storage. The `caches` of a view is no cache storage.
    // The slot of a `thread_local!` is no web storage.
    !r.krate.starts_with("ambre_")
        && !["std", "core", "alloc"].contains(&r.krate.as_str())
        && (STORAGE_CRATES.contains(&r.krate.as_str())
            || STORAGE_NAMES.iter().any(|n| r.named(n))
            || r.named_by(|n| n.starts_with("Idb") || n.to_lowercase().contains("cookie")))
}

/// Whether an item reaches the browser's database, where the kept session
/// lives (`SYNC-060`, `ambre-spec-session.md` `SRV-323`).
pub(super) fn browser_database(r: &Reached) -> bool {
    r.named("indexed_db") || r.named_by(|n| n.starts_with("Idb"))
}

/// Whether an item is a colour of the paint crates (`CANVAS-060`). That is
/// a named constant of a colour type or of the palette, or a colour built
/// from its components.
pub(super) fn colour(r: &Reached) -> bool {
    if !["color", "peniko"].contains(&r.krate.as_str()) {
        return false;
    }
    let constant = |n: &str| {
        n.chars().next().is_some_and(|c| c.is_ascii_uppercase())
            && n.chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
    };
    let colour_type = r.owner.as_deref().is_some_and(|o| {
        [
            "Color",
            "AlphaColor",
            "OpaqueColor",
            "PremulColor",
            "DynamicColor",
        ]
        .contains(&o)
    });
    let built = ["new", "from_rgb", "from_rgb8", "from_rgba8"].contains(&r.name.as_str());
    (colour_type && (constant(&r.name) || built))
        || (matches!(r.kind, DefKind::Const) && r.modules.iter().any(|m| m == "palette"))
}

/// Whether an item leaves the subset both graphics back ends share: a
/// compute pass or pipeline, a storage buffer or a storage texture
/// (`UI-THREAD-005`).
pub(super) fn compute(r: &Reached) -> bool {
    r.krate.starts_with("wgpu")
        && (r.named_by(|n| {
            n.starts_with("ComputePass")
                || n.starts_with("ComputePipeline")
                || n.starts_with("StorageTexture")
        }) || r.name == "create_compute_pipeline"
            || (r.owner.as_deref() == Some("BufferUsages") && r.name == "STORAGE")
            || (r.owner.as_deref() == Some("BufferBindingType") && r.name == "Storage"))
}

/// Whether an item waits (`UI-THREAD-002`). That is the conduit's parking
/// handle or its parking send, a parked thread, a futex, a condition, or an
/// executor run to completion.
pub(super) fn blocking(r: &Reached) -> bool {
    ["Waiter", "WorkerSender", "Condvar"]
        .iter()
        .any(|n| r.named(n))
        || (matches!(r.kind, DefKind::AssocFn) && r.name == "wait")
        || (r.owner.as_deref() == Some("Atomics") && r.name.starts_with("wait"))
        || (["std", "core"].contains(&r.krate.as_str())
            && r.modules.iter().any(|m| m == "thread")
            && r.name.starts_with("park"))
        || r.name == "block_on"
}

/// Whether an item draws from a page element: a canvas, a drawing context
/// on one, or the `<canvas>` element of the interface toolkit
/// (`UI-THREAD-058`).
pub(super) fn drawing(r: &Reached) -> bool {
    (r.krate == "web_sys"
        && (r.named_by(|n| {
            n.starts_with("HtmlCanvasElement")
                || n.starts_with("CanvasRenderingContext2d")
                || n.starts_with("OffscreenCanvas")
                || n.starts_with("WebGl")
        }) || r.name.starts_with("get_context")))
        || (["tachys", "leptos"].contains(&r.krate.as_str())
            && matches!(r.kind, DefKind::Fn)
            && r.name == "canvas")
}

/// Whether an item of the CRDT engine is an address and not the document: a
/// tree node's identifier (`UI-THREAD-020`).
pub(super) fn address(r: &Reached) -> bool {
    r.named("TreeID")
}

impl Gate {
    /// Refuses the name at `span` when it reaches what a boundary closes to
    /// the file that writes it. `def` is what the name resolves to.
    pub fn bound_check(&mut self, tcx: TyCtxt<'_>, def: DefId, span: Span) {
        // An alias resolves to itself, so the items its target names are read
        // too: an alias declared in another crate hides nothing.
        if matches!(tcx.def_kind(def), DefKind::TyAlias) {
            let target = tcx.type_of(def).instantiate_identity().skip_normalization();
            let named: Vec<DefId> = target
                .walk()
                .filter_map(|arg| arg.as_type())
                .filter_map(|ty| match ty.kind() {
                    ty::Adt(adt, _) => Some(adt.did()),
                    ty::Foreign(foreign) => Some(*foreign),
                    _ => None,
                })
                .collect();
            // An alias of this crate names the file it is declared in, so a
            // boundary may open it to the files that use it (`ARCH-121`).
            let via = if def.is_local() {
                let at = place::position(tcx, &self.unit, tcx.def_span(def));
                shown_paths(&self.unit.cwd, &at.path)
            } else {
                Vec::new()
            };
            for target in named {
                self.reached_check(tcx, target, span, &via);
            }
        }
        self.reached_check(tcx, def, span, &[]);
    }

    /// Refuses the item `def` named at `span` when a boundary closes it to
    /// the file. `via` is the file of the alias of this crate the line
    /// reaches it through, if any.
    fn reached_check(&mut self, tcx: TyCtxt<'_>, def: DefId, span: Span, via: &[String]) {
        self.logic_view_reach(tcx, def, span);
        let mut reached = reached(tcx, def);
        reached.document = self.document(tcx, def);
        reached.via = via.to_vec();
        let open: Vec<&Bound> = BOUNDS
            .iter()
            .chain(crate::chrome::BOUNDS)
            .filter(|b| (!self.test || b.reads == Reads::AllCode) && (b.reaches)(&reached))
            .collect();
        if open.is_empty() {
            return;
        }
        let at = place::position(tcx, &self.unit, span);
        let files = shown_paths(&self.unit.cwd, &at.path);
        for bound in open {
            if !files.iter().any(|f| (bound.closed)(f)) {
                continue;
            }
            // One refusal per rule and line: a path names its type and its
            // method on one line.
            if !self.bounded.insert((bound.rows, at.at())) {
                continue;
            }
            let path = tcx.def_path_str(def);
            self.refuse(
                "boundary",
                format!("{}: {}: `{path}` ({})", at.at(), bound.what, bound.rows),
            );
        }
    }

    /// Whether `def` is, or belongs to, a type of the workspace that holds
    /// the document (`UI-THREAD-020`). A function whose signature takes or
    /// returns such a type counts too. So a view that receives an engine
    /// state from a call, under no name of its own, is read too.
    fn document(&mut self, tcx: TyCtxt<'_>, def: DefId) -> bool {
        if named_type(tcx, def).is_some_and(|adt| self.holder(tcx, adt)) {
            return true;
        }
        if !matches!(tcx.def_kind(def), DefKind::Fn | DefKind::AssocFn) {
            return false;
        }
        let sig = tcx
            .fn_sig(def)
            .instantiate_identity()
            .skip_normalization()
            .skip_binder();
        let named: Vec<DefId> = sig
            .inputs_and_output
            .iter()
            .flat_map(|ty| ty.walk())
            .filter_map(|arg| arg.as_type())
            .filter_map(|ty| match ty.kind() {
                ty::Adt(adt, _) => Some(adt.did()),
                _ => None,
            })
            .collect();
        named.into_iter().any(|adt| self.holder(tcx, adt))
    }

    /// Whether the type `adt` holds the document, each type read once per
    /// unit.
    fn holder(&mut self, tcx: TyCtxt<'_>, adt: DefId) -> bool {
        if let Some(&holds) = self.documents.get(&adt) {
            return holds;
        }
        let holds = holds_document(tcx, adt, &mut FxHashSet::default());
        self.documents.insert(adt, holds);
        holds
    }

    /// Refuses a literal that a generator module embeds or reads off the build
    /// host. `include_bytes!`, `include_str!`, `env!` and `option_env!` write
    /// one, whoever calls the macro (`FIXTURE-032`).
    pub fn embedded_literal(&mut self, tcx: TyCtxt<'_>, span: Span) {
        let Some(name) = host_macro(span) else {
            return;
        };
        let at = place::position(tcx, &self.unit, span);
        let files = shown_paths(&self.unit.cwd, &at.path);
        if self.test || !files.iter().any(|f| generator_module(f)) {
            return;
        }
        if self.bounded.insert(("FIXTURE-032", at.at())) {
            self.refuse(
                "boundary",
                format!(
                    "{}: a generator reads besides its seed: `{name}!` (FIXTURE-032)",
                    at.at()
                ),
            );
        }
    }

    /// Refuses the JavaScript name of the density outside `density.rs`: a
    /// `Reflect` read spells it as a string (`CANVAS-031`).
    pub fn density_literal(&mut self, tcx: TyCtxt<'_>, text: &str, span: Span) {
        if text != DENSITY_PROPERTY {
            return;
        }
        let at = place::position(tcx, &self.unit, span);
        let files = shown_paths(&self.unit.cwd, &at.path);
        if files
            .iter()
            .any(|f| f.starts_with("crates/") && f != DENSITY)
        {
            self.refuse(
                "boundary",
                format!(
                    "{}: reads the display density outside density.rs: \"{DENSITY_PROPERTY}\" \
                     (CANVAS-031, CANVAS-043)",
                    at.at()
                ),
            );
        }
    }

    /// Records a type, an alias or a trait of the worker, the relay or the
    /// protocol (`ARCH-006`). Refuses a message enum of `ambre-bus` other
    /// than the envelopes (`BUS-032`).
    pub fn declaration(&mut self, tcx: TyCtxt<'_>, item: &hir::Item<'_>, def: LocalDefId) {
        let Some(ident) = item.kind.ident() else {
            return;
        };
        let declares = matches!(
            item.kind,
            hir::ItemKind::Struct(..)
                | hir::ItemKind::Enum(..)
                | hir::ItemKind::Union(..)
                | hir::ItemKind::TyAlias(..)
                | hir::ItemKind::Trait { .. }
        );
        if !declares {
            return;
        }
        let name = ident.as_str();
        let at = place::position(tcx, &self.unit, ident.span);
        if self.unit.krate == "ambre-bus"
            && matches!(item.kind, hir::ItemKind::Enum(..))
            && (name.ends_with("Command") || name.ends_with("Event"))
            && !BUS_ENVELOPES.contains(&name)
        {
            self.refuse(
                "boundary",
                format!(
                    "{}: the bus declares an application's message `{name}`: it belongs to the \
                     application's crate (BUS-032, ARCH-070)",
                    at.at()
                ),
            );
        }
        if ["ambre-protocol", "ambre-sync", "ambre-server"].contains(&self.unit.krate.as_str()) {
            let public = if tcx.visibility(def.to_def_id()).is_public() {
                "public"
            } else {
                "private"
            };
            let krate = self.unit.krate.clone();
            self.record(&["decl", &krate, name, public, &at.at()]);
        }
    }
}
