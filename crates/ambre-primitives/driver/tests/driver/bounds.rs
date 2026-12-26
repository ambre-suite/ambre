//! The crate boundaries, read with types. Each test plants a breach that a
//! scan of the text lets through: an alias, a re-export or an item a macro
//! writes. The driver refuses it (`ARCH-001`, `ARCH-005`, `ARCH-006`,
//! `ARCH-011`, `ARCH-018`, `ARCH-145`, `ARCH-121`, `BUS-021`, `BUS-032`, `CANVAS-028`, `CANVAS-031`,
//! `CANVAS-090`, `SYNC-054`, `SYNC-060`, `UI-THREAD-052`, `UI-THREAD-064`).

use crate::harness::{Build, Workspace, of};

/// The boundary refusals in `records`.
fn refused(records: &[String]) -> Vec<String> {
    of(records, "refuse")
        .into_iter()
        .filter_map(|l| l.strip_prefix("boundary\t").map(str::to_owned))
        .collect()
}

/// A stand-in for the browser bindings, with the names the boundaries read.
const WEB_SYS: &str = "pub struct Window;\n\
    impl Window {\n\
        pub fn fetch_with_str(&self, _: &str) {}\n\
        pub fn device_pixel_ratio(&self) -> f64 { 1.0 }\n\
        pub fn local_storage(&self) -> Option<Storage> { None }\n\
        pub fn open_with_url(&self, _: &str) {}\n\
        pub fn location(&self) -> Location { Location }\n\
    }\n\
    pub struct Location;\n\
    impl Location {\n\
        pub fn set_href(&self, _: &str) {}\n\
        pub fn hash(&self) -> String { String::new() }\n\
    }\n\
    pub struct Storage;\n\
    pub struct IdbFactory;\n\
    pub struct WebSocket;\n\
    impl WebSocket { pub fn new(_: &str) -> Self { WebSocket } }\n\
    pub struct Worker;\n\
    impl Worker { pub fn new(_: &str) -> Self { Worker } }\n\
    pub struct SharedWorker;\n\
    pub struct ServiceWorker;\n\
    impl ServiceWorker { pub fn post_message(&self) {} }\n\
    pub struct ServiceWorkerContainer;\n\
    impl ServiceWorkerContainer {\n\
        pub fn register(&self, _: &str) {}\n\
        pub fn controller(&self) -> Option<ServiceWorker> { None }\n\
    }\n";

/// A foreign crate that re-exports browser types under names of its own, as
/// a helper crate of the ecosystem does.
const HELPERS: &str = "pub use web_sys::SharedWorker as Shared;\n\
    pub use web_sys::Storage as Store;\n";

/// The workspace with the browser bindings, the helper crate and a core crate
/// that re-exports the socket and opens it from a macro.
fn browser(name: &str) -> Workspace {
    let ws = Workspace::new(name);
    ws.file("crates/web-sys/src/lib.rs", WEB_SYS);
    ws.file("crates/helpers/src/lib.rs", HELPERS);
    ws.file(
        "crates/ambre-core/src/lib.rs",
        "pub use web_sys::WebSocket as Pipe;\n\
         #[macro_export]\n\
         macro_rules! open { ($u:expr) => { $crate::Pipe::new($u) } }\n",
    );
    ws.compile("web_sys", "web-sys", &[], Build::Shipped);
    ws.compile("helpers", "helpers", &["web_sys"], Build::Shipped);
    ws
}

// The launcher opens the socket through an alias and through a macro of
// another crate. Its text names neither `WebSocket::new` nor a fetch, so a
// scan lets both through. The worker opens freely (`ARCH-005`).
#[test]
fn a_network_call_through_an_alias_or_a_macro_is_refused_outside_the_worker() {
    let ws = browser("network");
    let core = ws.compile("ambre_core", "ambre-core", &["web_sys"], Build::Shipped);
    assert_eq!(refused(&core), Vec::<String>::new());
    let body = "use web_sys::WebSocket as Socket;\n\
        pub fn alias() { let _ = Socket::new(\"wss://relay\"); }\n\
        pub fn hidden() { let _ = ambre_core::open!(\"wss://relay\"); }\n";
    ws.file("crates/ambre-app/src/lib.rs", body);
    let app = ws.compile(
        "ambre_app",
        "ambre-app",
        &["web_sys", "ambre_core"],
        Build::Shipped,
    );
    let app = refused(&app);
    assert_eq!(app.len(), 2, "{app:#?}");
    assert!(
        app[0].starts_with("crates/ambre-app/src/lib.rs:2: a network call"),
        "{app:#?}"
    );
    assert!(
        app[1].starts_with("crates/ambre-app/src/lib.rs:3: a network call"),
        "{app:#?}"
    );
    // A test build reads the test code as well.
    let tests = ws.compile(
        "ambre_app",
        "ambre-app",
        &["web_sys", "ambre_core"],
        Build::Test,
    );
    assert_eq!(refused(&tests).len(), 2);
    ws.file("crates/ambre-sync/src/lib.rs", body);
    let sync = ws.compile(
        "ambre_sync",
        "ambre-sync",
        &["web_sys", "ambre_core"],
        Build::Shipped,
    );
    assert_eq!(refused(&sync), Vec::<String>::new());
}

// A worker spawned through an alias outside the spawner, and a shared worker
// reached through a foreign re-export (`ARCH-001`, `ARCH-011`).
#[test]
fn a_worker_spawned_through_an_alias_or_shared_through_a_re_export_is_refused() {
    let ws = browser("workers");
    ws.file(
        "crates/ambre-app/src/lib.rs",
        "pub mod platform;\n\
         type Spawn = web_sys::Worker;\n\
         pub fn spawn() { let _ = Spawn::new(\"sync.js\"); }\n\
         pub fn tab(_: helpers::Shared) {}\n",
    );
    ws.file("crates/ambre-app/src/platform/mod.rs", "pub mod browser;\n");
    ws.file(
        "crates/ambre-app/src/platform/browser.rs",
        "pub fn spawn() { let _ = web_sys::Worker::new(\"sync.js\"); }\n",
    );
    let app = ws.compile(
        "ambre_app",
        "ambre-app",
        &["web_sys", "helpers"],
        Build::Shipped,
    );
    let app = refused(&app);
    assert_eq!(app.len(), 2, "{app:#?}");
    assert!(
        app[0].starts_with("crates/ambre-app/src/lib.rs:3: a worker spawned"),
        "{app:#?}"
    );
    assert!(
        app[1].starts_with("crates/ambre-app/src/lib.rs:4: a worker that two tabs"),
        "{app:#?}"
    );
}

// The push file registers the one service worker, and reaches neither the
// worker it registered nor a shared one. Any other file that names the
// container is refused (`ARCH-011`, `ARCH-145`).
#[test]
fn the_push_file_registers_the_service_worker_and_reaches_no_more() {
    let ws = browser("service");
    ws.file(
        "crates/ambre-app/src/lib.rs",
        "pub mod push;\n\
         pub fn other(c: &web_sys::ServiceWorkerContainer) { c.register(\"/sw.js\"); }\n",
    );
    ws.file(
        "crates/ambre-app/src/push.rs",
        "pub fn register(c: &web_sys::ServiceWorkerContainer) { c.register(\"/sw.js\"); }\n\
         pub fn talk(c: &web_sys::ServiceWorkerContainer) { let _ = c.controller(); }\n\
         pub fn share(_: helpers::Shared) {}\n",
    );
    let app = ws.compile(
        "ambre_app",
        "ambre-app",
        &["web_sys", "helpers"],
        Build::Shipped,
    );
    let app = refused(&app);
    assert!(
        app.iter()
            .any(|l| l.starts_with("crates/ambre-app/src/lib.rs:2: a worker that two tabs")),
        "{app:#?}"
    );
    let push: Vec<_> = app
        .iter()
        .filter(|l| l.starts_with("crates/ambre-app/src/push.rs"))
        .collect();
    assert!(
        push.iter().all(|l| l.contains("beyond its registration")),
        "{push:#?}"
    );
    assert!(
        push.iter()
            .any(|l| l.starts_with("crates/ambre-app/src/push.rs:2:")),
        "{push:#?}"
    );
    assert!(
        push.iter()
            .any(|l| l.starts_with("crates/ambre-app/src/push.rs:3:")),
        "{push:#?}"
    );
    assert!(
        !push
            .iter()
            .any(|l| l.starts_with("crates/ambre-app/src/push.rs:1:")),
        "{push:#?}"
    );
}

// The worker reaches browser storage through a name a helper crate gives it
// (`SYNC-054`, `SYNC-060`).
#[test]
fn browser_storage_under_a_foreign_name_is_refused_in_the_worker() {
    let ws = browser("storage");
    ws.file(
        "crates/ambre-sync/src/lib.rs",
        "pub fn keep(_: Option<helpers::Store>) {}\n",
    );
    let sync = ws.compile(
        "ambre_sync",
        "ambre-sync",
        &["web_sys", "helpers"],
        Build::Shipped,
    );
    let sync = refused(&sync);
    assert_eq!(sync.len(), 1, "{sync:#?}");
    assert!(
        sync[0].starts_with("crates/ambre-sync/src/lib.rs:1: the Sync worker reaches browser"),
        "{sync:#?}"
    );
}

// The kept session alone reaches the browser database in the worker, and
// web storage stays refused there too (`SYNC-060`).
#[test]
fn the_kept_session_alone_reaches_the_browser_database_in_the_worker() {
    let ws = browser("kept");
    ws.file(
        "crates/ambre-sync/src/lib.rs",
        "pub mod kept;\n\
         pub fn other(_: Option<web_sys::IdbFactory>) {}\n",
    );
    ws.file("crates/ambre-sync/src/kept/mod.rs", "pub mod session;\n");
    ws.file(
        "crates/ambre-sync/src/kept/session.rs",
        "pub fn keep(_: Option<web_sys::IdbFactory>) {}\n\
         pub fn plain(_: Option<helpers::Store>) {}\n",
    );
    let sync = ws.compile(
        "ambre_sync",
        "ambre-sync",
        &["web_sys", "helpers"],
        Build::Shipped,
    );
    let sync = refused(&sync);
    assert_eq!(sync.len(), 2, "{sync:#?}");
    assert!(
        sync.iter().any(|r| r.starts_with(
            "crates/ambre-sync/src/kept/session.rs:2: the kept session reaches browser"
        )),
        "{sync:#?}"
    );
    assert!(
        sync.iter()
            .any(|r| r
                .starts_with("crates/ambre-sync/src/lib.rs:2: the Sync worker reaches browser")),
        "{sync:#?}"
    );
}

// The PDF back end reached through a foreign re-export outside a Logic
// directory, and the same call from one (`CANVAS-028`).
#[test]
fn the_pdf_back_end_under_a_foreign_name_is_refused_outside_the_logic_thread() {
    let ws = Workspace::new("pdf");
    ws.file("crates/krilla/src/lib.rs", "pub struct Document;\n");
    ws.file(
        "crates/printer/src/lib.rs",
        "pub use krilla::Document as Page;\n",
    );
    ws.compile("krilla", "krilla", &[], Build::Shipped);
    ws.compile("printer", "printer", &["krilla"], Build::Shipped);
    ws.file(
        "crates/ambre-toile/src/lib.rs",
        "pub mod logic;\npub fn print(_: printer::Page) {}\n",
    );
    ws.file(
        "crates/ambre-toile/src/logic/mod.rs",
        "pub fn print(_: printer::Page) {}\n",
    );
    let toile = ws.compile("ambre_toile", "ambre-toile", &["printer"], Build::Shipped);
    let toile = refused(&toile);
    assert_eq!(toile.len(), 1, "{toile:#?}");
    assert!(
        toile[0].starts_with("crates/ambre-toile/src/lib.rs:2: the PDF back end"),
        "{toile:#?}"
    );
}

// An application opens an address through an alias of the window. It also
// sends the page to one through its location, and a read of the location
// passes. In the launcher, the host's opener alone opens an address, and the
// shell still sends the page to a document (`UI-THREAD-052`).
#[test]
fn an_address_opened_outside_the_host_opener_is_refused() {
    let ws = browser("address");
    ws.file(
        "crates/ambre-trame/src/lib.rs",
        "use web_sys::Window as Tab;\n\
         pub fn open(w: &Tab) { w.open_with_url(\"https://a\"); }\n\
         pub fn go(w: &web_sys::Window) { w.location().set_href(\"https://a\"); }\n\
         pub fn read(w: &web_sys::Window) -> String { w.location().hash() }\n",
    );
    let trame = refused(&ws.compile("ambre_trame", "ambre-trame", &["web_sys"], Build::Shipped));
    assert_eq!(trame.len(), 2, "{trame:#?}");
    assert!(
        trame[0].starts_with("crates/ambre-trame/src/lib.rs:2: a tab opened"),
        "{trame:#?}"
    );
    assert!(
        trame[1].starts_with("crates/ambre-trame/src/lib.rs:3: an application sends"),
        "{trame:#?}"
    );
    let open = "pub fn open(w: &web_sys::Window) { w.open_with_url(\"https://a\"); }\n";
    ws.file(
        "crates/ambre-app/src/lib.rs",
        &format!(
            "pub mod host;\n{open}\
             pub fn go(w: &web_sys::Window) {{ w.location().set_href(\"/t/1\"); }}\n"
        ),
    );
    ws.file("crates/ambre-app/src/host/mod.rs", "pub mod links;\n");
    ws.file("crates/ambre-app/src/host/links.rs", open);
    let app = refused(&ws.compile("ambre_app", "ambre-app", &["web_sys"], Build::Shipped));
    assert_eq!(app.len(), 1, "{app:#?}");
    assert!(
        app[0].starts_with("crates/ambre-app/src/lib.rs:2: a tab opened"),
        "{app:#?}"
    );
}

// The density read by its method and by its JavaScript name outside
// `density.rs`, and inside it (`CANVAS-031`, `CANVAS-043`).
#[test]
fn the_density_read_by_method_or_by_name_is_refused_outside_its_file() {
    let ws = browser("density");
    let read = "pub fn ratio(w: &web_sys::Window) -> f64 { w.device_pixel_ratio() }\n\
        pub fn by_name() -> &'static str { \"devicePixelRatio\" }\n";
    ws.file(
        "crates/ambre-canvas/src/lib.rs",
        &format!("pub mod density;\n{read}"),
    );
    ws.file("crates/ambre-canvas/src/density.rs", read);
    let canvas = ws.compile("ambre_canvas", "ambre-canvas", &["web_sys"], Build::Shipped);
    let canvas = refused(&canvas);
    assert_eq!(canvas.len(), 2, "{canvas:#?}");
    assert!(
        canvas
            .iter()
            .all(|r| r.starts_with("crates/ambre-canvas/src/lib.rs:")),
        "{canvas:#?}"
    );
}

// The launcher names a variant through an alias of the enum, and a command id
// through a renamed crate (`ARCH-018`).
#[test]
fn an_application_variant_or_command_id_under_an_alias_is_refused_in_the_launcher() {
    let ws = Workspace::new("launcher");
    ws.file(
        "crates/ambre-trame/src/lib.rs",
        "pub enum TrameCommand { Insert, Clear(u8) }\n\
         pub mod chrome { pub const BOLD: u8 = 1; pub const COMMANDS: &[u8] = &[BOLD]; pub const UNTAGGED: &[u8] = COMMANDS; }\n",
    );
    ws.compile("ambre_trame", "ambre-trame", &[], Build::Shipped);
    ws.file(
        "crates/ambre-app/src/lib.rs",
        "use ambre_trame::TrameCommand as T;\n\
         use ambre_trame as grid;\n\
         pub fn send() -> T { T::Insert }\n\
         pub fn clear() -> T { T::Clear(grid::chrome::BOLD) }\n\
         pub fn ids() -> &'static [u8] { grid::chrome::COMMANDS }\n\
         pub fn untagged() -> &'static [u8] { grid::chrome::UNTAGGED }\n",
    );
    let app = ws.compile("ambre_app", "ambre-app", &["ambre_trame"], Build::Shipped);
    let app = refused(&app);
    assert_eq!(app.len(), 2, "{app:#?}");
    assert!(
        app[0].starts_with("crates/ambre-app/src/lib.rs:3: the launcher names application logic"),
        "{app:#?}"
    );
    assert!(
        app[1].starts_with("crates/ambre-app/src/lib.rs:4: the launcher names application logic"),
        "{app:#?}"
    );
}

// The Logic runtime names Murmure in its content sums and its dispatch alone
// (`ARCH-121`). A module beside them reaches it through an alias, a glob and
// a method call, and each one is refused. An envelope the content sums
// declare as an alias over Murmure's plane stays open to every module.
#[test]
fn murmure_named_by_the_logic_runtime_outside_its_sums_and_its_dispatch_is_refused() {
    let ws = Workspace::new("logic_murmure");
    ws.file(
        "crates/ambre-murmure/src/lib.rs",
        "pub enum MurmureCommand { Send }\n\
         pub struct Plane;\n\
         pub struct Runtime;\n\
         impl Runtime { pub fn open(&mut self) {} }\n",
    );
    ws.compile("ambre_murmure", "ambre-murmure", &[], Build::Shipped);
    ws.file(
        "crates/ambre-logic/src/lib.rs",
        "pub mod app;\nmod dispatch;\nmod channels;\n",
    );
    ws.file(
        "crates/ambre-logic/src/app.rs",
        "pub enum AppCommand { Murmure(ambre_murmure::MurmureCommand) }\n\
         pub type UiEvent = Option<ambre_murmure::Plane>;\n",
    );
    ws.file(
        "crates/ambre-logic/src/dispatch.rs",
        "pub struct Murmure { pub runtime: ambre_murmure::Runtime }\n\
         pub fn route(m: &mut Murmure) { m.runtime.open() }\n",
    );
    ws.file(
        "crates/ambre-logic/src/channels.rs",
        "use ambre_murmure as chat;\n\
         use ambre_murmure::*;\n\
         pub fn send() -> chat::MurmureCommand { MurmureCommand::Send }\n\
         pub fn open(m: &mut crate::dispatch::Murmure) { m.runtime.open() }\n\
         pub fn emit(_: crate::app::UiEvent) {}\n\
         pub type Local = Option<Plane>;\n\
         pub fn local(_: Local) {}\n",
    );
    let logic = ws.compile(
        "ambre_logic",
        "ambre-logic",
        &["ambre_murmure"],
        Build::Shipped,
    );
    let logic = refused(&logic);
    let lines: Vec<&str> = logic
        .iter()
        .map(|r| r.split(": the").next().unwrap_or_default())
        .collect();
    assert!(
        logic
            .iter()
            .all(|r| r.contains("the Logic runtime names Murmure outside its content sums")),
        "{logic:#?}"
    );
    for line in [3, 4, 7] {
        let at = format!("crates/ambre-logic/src/channels.rs:{line}");
        assert!(lines.contains(&at.as_str()), "{at} is refused: {logic:#?}");
    }
    assert!(
        !lines.contains(&"crates/ambre-logic/src/channels.rs:5"),
        "an envelope of the content sums is open: {logic:#?}"
    );
    assert!(
        lines
            .iter()
            .all(|l| l.starts_with("crates/ambre-logic/src/channels.rs")),
        "the sums and the dispatch may name Murmure: {logic:#?}"
    );
}

// The worker reaches the application module of the bus through a re-export
// that never spells it (`BUS-021`). The bus declares an application's enum
// through a macro (`BUS-032`).
#[test]
fn the_bus_and_the_worker_hold_no_application_message_behind_a_macro_or_a_re_export() {
    let ws = Workspace::new("bus");
    ws.file(
        "crates/ambre-bus/src/lib.rs",
        "pub mod app { pub struct Payload; pub mod murmure { pub struct ChannelName; } }\n\
         pub use app::Payload as Opaque;\n\
         pub enum SyncCommand { Push }\n\
         macro_rules! message { ($name:ident) => { pub enum $name { Insert } } }\n\
         message!(TrameCommand);\n",
    );
    let bus = ws.compile("ambre_bus", "ambre-bus", &[], Build::Shipped);
    let bus = refused(&bus);
    assert_eq!(bus.len(), 1, "{bus:#?}");
    assert!(
        bus[0].starts_with("crates/ambre-bus/src/lib.rs:5: the bus declares an application's"),
        "{bus:#?}"
    );
    ws.file(
        "crates/ambre-sync/src/lib.rs",
        "pub fn relay(_: ambre_bus::Opaque, _: ambre_bus::SyncCommand) {}\n\
         pub fn list(_: ambre_bus::app::murmure::ChannelName) {}\n",
    );
    let sync = ws.compile("ambre_sync", "ambre-sync", &["ambre_bus"], Build::Shipped);
    let sync = refused(&sync);
    assert_eq!(sync.len(), 1, "{sync:#?}");
    assert!(
        sync[0].starts_with("crates/ambre-sync/src/lib.rs:1: the worker names an application"),
        "{sync:#?}"
    );
}

// The driver records a type of the worker whatever its visibility, and a
// type a macro writes too. The judge holds each against the wire types
// (`ARCH-006`).
#[test]
fn every_type_the_worker_declares_is_recorded_a_macro_written_one_included() {
    let ws = Workspace::new("wire");
    ws.file(
        "crates/ambre-protocol/src/lib.rs",
        "pub struct Hello;\nstruct Inner;\n",
    );
    let protocol = ws.compile("ambre_protocol", "ambre-protocol", &[], Build::Shipped);
    let decls = of(&protocol, "decl");
    assert!(
        decls.contains(
            &"ambre-protocol\tHello\tpublic\tcrates/ambre-protocol/src/lib.rs:1".to_owned()
        ),
        "{decls:#?}"
    );
    assert!(
        decls.contains(
            &"ambre-protocol\tInner\tprivate\tcrates/ambre-protocol/src/lib.rs:2".to_owned()
        ),
        "{decls:#?}"
    );
    ws.file(
        "crates/ambre-sync/src/lib.rs",
        "macro_rules! wire { ($name:ident) => { struct $name; } }\nwire!(Hello);\n",
    );
    let sync = ws.compile("ambre_sync", "ambre-sync", &[], Build::Shipped);
    assert_eq!(
        of(&sync, "decl"),
        vec!["ambre-sync\tHello\tprivate\tcrates/ambre-sync/src/lib.rs:2".to_owned()]
    );
}

// A stand-in for parley, with the three builders a layout starts from.
const PARLEY: &str = "pub struct LayoutContext;\n\
    pub struct FontContext;\n\
    impl LayoutContext {\n\
        pub fn ranged_builder(&mut self, _: &mut FontContext) {}\n\
        pub fn style_run_builder(&mut self, _: &mut FontContext) {}\n\
        pub fn tree_builder(&mut self, _: &mut FontContext) {}\n\
    }\n";

// A layout built through a renamed parley type, in a shipped build and in a
// test build, outside `shaping.rs`. The one constructor builds freely
// (`CANVAS-090`).
#[test]
fn a_layout_built_outside_the_one_constructor_is_refused() {
    let ws = Workspace::new("text_builder");
    ws.file("crates/parley/src/lib.rs", PARLEY);
    ws.compile("parley", "parley", &[], Build::Shipped);
    let build = "pub fn ranged(l: &mut Cx, f: &mut parley::FontContext) { l.ranged_builder(f) }\n\
        pub fn runs(l: &mut Cx, f: &mut parley::FontContext) { l.style_run_builder(f) }\n\
        pub fn tree(l: &mut Cx, f: &mut parley::FontContext) { Cx::tree_builder(l, f) }\n";
    let body = format!("use parley::LayoutContext as Cx;\n{build}");
    ws.file(
        "crates/ambre-draw/src/lib.rs",
        &format!("pub mod shaping;\n{body}"),
    );
    ws.file("crates/ambre-draw/src/shaping.rs", &body);
    let draw = refused(&ws.compile("ambre_draw", "ambre-draw", &["parley"], Build::Shipped));
    assert_eq!(draw.len(), 3, "{draw:#?}");
    assert!(
        draw.iter()
            .all(|r| r.starts_with("crates/ambre-draw/src/lib.rs:")
                && r.contains("outside `ambre_draw::text_builder`")),
        "{draw:#?}"
    );
    ws.file(
        "crates/ambre-canvas/src/lib.rs",
        &format!("#[cfg(test)]\nmod tests {{\n{body}}}\n"),
    );
    let canvas = refused(&ws.compile("ambre_canvas", "ambre-canvas", &["parley"], Build::Test));
    assert_eq!(canvas.len(), 3, "{canvas:#?}");
}

// A Logic file of Toile reaches a view module and the content runtime. The
// one path the list names, under an alias of the crate root and under a
// re-export, is a fact the judge joins. A path the list does not name is
// refused, the runtime reached through a re-export included. A view, the
// crate root and a test build reach freely (`UI-THREAD-064`).
#[test]
fn a_logic_path_to_the_view_code_is_refused_unless_listed() {
    let ws = Workspace::new("logic-view");
    ws.file(
        "crates/ambre-canvas/src/lib.rs",
        "pub mod theme { pub struct Theme; }\npub use theme::Theme;\n",
    );
    ws.compile("ambre_canvas", "ambre-canvas", &[], Build::Shipped);
    ws.file(
        "crates/ambre-toile/src/lib.rs",
        "pub mod logic;\npub mod ui;\npub use ui::walk::Walk as Board;\n",
    );
    ws.file(
        "crates/ambre-toile/src/ui/mod.rs",
        "pub mod walk {\n\
             pub mod board { pub struct Walk; pub fn paint(_: &ambre_canvas::Theme) {} }\n\
             pub use board::{Walk, paint};\n\
         }\n\
         pub mod hit { pub fn hit() -> bool { crate::ui::walk::paint(&ambre_canvas::Theme); true } }\n",
    );
    ws.file(
        "crates/ambre-toile/src/logic/mod.rs",
        "pub mod state { pub mod export; pub mod boolean; }\n",
    );
    ws.file(
        "crates/ambre-toile/src/logic/state/export.rs",
        "pub fn listed() -> crate::Board { crate::ui::walk::paint(&ambre_canvas::Theme); crate::Board }\n\
         pub fn unlisted() -> bool { crate::ui::hit::hit() }\n",
    );
    ws.file(
        "crates/ambre-toile/src/logic/state/boolean.rs",
        "pub fn themed(_: ambre_canvas::Theme) {}\n",
    );
    let toile = ws.compile(
        "ambre_toile",
        "ambre-toile",
        &["ambre_canvas"],
        Build::Shipped,
    );
    let refusals = refused(&toile);
    assert_eq!(refusals.len(), 2, "{refusals:#?}");
    assert!(
        refusals[0].starts_with(
            "crates/ambre-toile/src/logic/state/boolean.rs:1: a Logic file reaches the view code \
             by a path no list names"
        ) && refusals[0].ends_with("in `ambre_canvas::theme` (UI-THREAD-064)"),
        "{refusals:#?}"
    );
    assert!(
        refusals[1].starts_with("crates/ambre-toile/src/logic/state/export.rs:2: a Logic file")
            && refusals[1].ends_with("in `ambre_toile::ui::hit` (UI-THREAD-064)"),
        "{refusals:#?}"
    );
    let facts = of(&toile, "fact");
    let export = "crates/ambre-toile/src/logic/state/export.rs";
    for module in ["ambre_toile::ui::walk::board", "ambre_canvas::theme"] {
        let key = format!("{export} -> {module}");
        assert!(
            facts.contains(&format!("logic-view-reached\t{key}\t{export}:1")),
            "{facts:#?}"
        );
        assert!(
            facts.contains(&format!("logic-view-listed\t{key}\t-")),
            "{facts:#?}"
        );
    }
    let tested = ws.compile("ambre_toile", "ambre-toile", &["ambre_canvas"], Build::Test);
    assert_eq!(refused(&tested), Vec::<String>::new());
    assert!(
        of(&tested, "fact")
            .iter()
            .all(|f| !f.starts_with("logic-view"))
    );
}
