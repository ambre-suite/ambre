"""Each check of `crate_boundaries.py`, against a tree that breaches it.

The green run proves nothing on its own: a check that cannot fail holds no
rule. Each case here moves one line of the real tree and asserts the breach is
named.
"""

import unittest
from pathlib import Path

import crate_boundaries as cb


class Tree:
    """The module pointed at a scratch tree, restored on exit."""

    def __init__(self, root: Path):
        self.root = root
        self.was = cb.ROOT

    def __enter__(self):
        cb.ROOT = self.root
        return self

    def __exit__(self, *_):
        cb.ROOT = self.was


def write(root: Path, rel: str, text: str) -> None:
    path = root / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


def read_back(root: Path, rel: str) -> str:
    path = root / rel
    return path.read_text() if path.exists() else ""


def scratch(tmp: str) -> Path:
    """A minimal tree that passes every check."""
    root = Path(tmp)
    write(root, "crates/ambre-app/Cargo.toml", '[dependencies]\nambre-logic = { path = "../ambre-logic" }\n')
    write(
        root,
        "crates/ambre-app/src/lib.rs",
        "// Fed by `TrameEvent::SheetList` (`ARCH-018`).\n"
        "fn relay(ev: &UiEvent) { trame_relay.absorb(ev); }\n"
        "fn keys() { register(trame_chrome::COMMANDS); }\n"
        "fn boot() { spawn(move || ambre_logic::run(bell)); }\n"
        "fn pre() { start.drain(&logic_to_sync_rx, post); }\n"
        "fn hook() { std::panic::set_hook(Box::new(|i| { ambre_canvas::signal_fatal(&m); })); }\n"
        "fn queues() {\n    let (ui_tx, ui_rx) =\n        conduit::to_worker::<LogicCommand>(CAP, &bell);\n"
        "    let shell = outbox::ShellOutbox::new(ui_tx);\n}\n"
        "fn turn() {\n    relay_tx.flush();\n    if relay_tx.take_refusal() { toasts.error(M); }\n}\n",
    )
    write(
        root,
        "crates/ambre-app/src/outbox.rs",
        "pub(crate) struct ShellOutbox { hold: StoredValue<Hold, LocalStorage> }\n"
        "fn new(to_logic: Sender<LogicCommand>) -> Self { Self::with_lane(Lane::new(to_logic)) }\n",
    )
    write(root, cb.DENSITY, "fn read() -> f64 { window.device_pixel_ratio() }\n")
    write(
        root,
        "crates/ambre-sync/Cargo.toml",
        '[lib]\ncrate-type = ["cdylib", "rlib"]\n\n[dependencies]\ngloo-net = { workspace = true }\n'
        'ambre-bus = { path = "../ambre-bus" }\n\n[lints]\nworkspace = true\n',
    )
    write(
        root,
        "Cargo.toml",
        '[workspace]\nmembers = [\n    "crates/ambre-sync",\n]\n\n'
        '[workspace.lints.clippy]\nunwrap_used = "deny"\n',
    )
    write(root, "crates/ambre-sync/src/http/rows.rs", "fn put() { gloo_net::http::Request::put(url); }\n")
    write(root, "crates/ambre-canvas/src/host.rs", "fn font() { window.fetch_with_str(url); }\n")
    write(
        root,
        cb.STYLESHEET,
        ".label {\n    display: none;\n}\n\n@media (min-width: 600px) {\n    .label {\n"
        "        display: inline;\n    }\n}\n",
    )
    write(root, "crates/ambre-canvas/src/render/quad.wgsl", "@vertex\nfn vs() {}\n")
    write(root, cb.PIPE, 'fn create() {\n    for (k, v) in [("tabindex", "0")] {}\n}\n')
    write(root, cb.COMPOSED_NAME, 'const UNTITLED: &str = "Untitled";\n')
    write(
        root,
        cb.PAGE,
        '<link data-trunk rel="rust" data-wasm-opt="0" />\n'
        '<link data-trunk rel="rust" href="../ambre-sync/Cargo.toml" data-type="worker"\n      data-loader-shim="true" />\n'
        '<link data-trunk rel="rust" href="../ambre-call/Cargo.toml" data-type="worker"\n      data-loader-shim="true" />\n'
        '<link data-trunk rel="copy-file" href="sw.js" />\n',
    )
    write(root, cb.SERVICE_WORKER, SHIM)
    write(root, cb.PUSH_PAGE, "fn o(o: &Init) { o.set_user_visible_only(true); }\n")
    write(
        root,
        "crates/ambre-app/src/platform/browser.rs",
        "fn spawn() {\n    web_sys::Worker::new(URL);\n"
        "    let e = Closure::new(|_| { ambre_canvas::signal_fatal(r); });\n"
        "    worker.set_onerror(Some(e));\n}\n",
    )
    write(root, "crates/ambre-bus/Cargo.toml", '[dependencies]\nambre-core = { path = "../ambre-core" }\n')
    write(root, "crates/ambre-trame/src/logic/mod.rs", "fn h(&mut self) -> Outcome { Outcome::default() }\n")
    return root


# The service worker of the passing tree: a push raises a notification.
SHIM = (
    "// A comment may name fetch( and WebAssembly.\n"
    'self.addEventListener("push", (event) => {\n'
    '  event.waitUntil(self.registration.showNotification("Ambre"));\n'
    "});\n"
)



class ButtonTypes(unittest.TestCase):
    """`CHROME-745`: a button of a view gives its type."""

    def breach(self, text: str) -> list[int]:
        return cb.untyped_buttons(text)

    def test_a_button_with_a_type_is_free(self):
        for text in (
            '<button type="button" class="a">',
            '<button\n    class="a"\n    on:click=move |_| go()\n    r#type="submit"\n>',
            '<button on:click=move |_| { if a > b { go() } } type="button">',
        ):
            self.assertEqual(self.breach(text), [], text)

    def test_a_button_with_no_type_is_refused(self):
        for text in (
            "<button>",
            '<button class="a">"type="</button>',
            '<button aria-label="type=x" on:click=move |_| go()>',
            '<button data-type="a">',
            '<button on:click=move |_| match a { _ => go() }><input type="text"/>',
        ):
            self.assertEqual(self.breach(text), [0], text)


class CrateBoundaries(unittest.TestCase):
    def run_checks(self, root: Path) -> list[str]:
        with Tree(root):
            errors: list[str] = []
            cb.check_gpu_subset(errors)
            cb.check_widths(errors)
            cb.check_accessibility(errors)
            cb.check_composed_names(errors)
            cb.check_forms(errors)
            cb.check_instances(errors)
            cb.check_service_worker(errors)
            return errors

    def breach(self, rel: str, text: str) -> list[str]:
        """The errors of the passing tree with one file written into it."""
        import tempfile

        with tempfile.TemporaryDirectory() as tmp:
            root = scratch(tmp)
            write(root, rel, text)
            return self.run_checks(root)

    def test_a_module_declared_for_the_tests_stays_free(self):
        import tempfile

        engine = 'fn s() -> &str { "Untitled" }\n'
        with tempfile.TemporaryDirectory() as tmp:
            root = scratch(tmp)
            view = '#[cfg(all(test, not(target_arch = "wasm32")))]\nmod view_tests;\nmod input;\n'
            write(root, "crates/ambre-trame/src/ui/view/mod.rs", view)
            write(root, "crates/ambre-trame/src/ui/view/view_tests.rs", engine)
            write(root, "crates/ambre-trame/src/ui/view/input.rs", engine)
            write(root, "crates/ambre-trame/src/ui/grid/mod.rs", "#[cfg(test)]\nmod tests;\n")
            write(root, "crates/ambre-trame/src/ui/grid/tests/mod.rs", "mod viewport;\n")
            write(root, "crates/ambre-trame/src/ui/grid/tests/viewport.rs", engine)
            errors = [e for e in self.run_checks(root) if "composed outside" in e]
        self.assertEqual(len(errors), 1, errors)
        self.assertIn("ui/view/input.rs", errors[0])

    def test_a_compute_shader_is_refused(self):
        errors = self.breach("crates/ambre-canvas/src/render/blur.wgsl", "@compute @workgroup_size(8)\nfn main() {}\n")
        self.assertTrue(any("outside the shared graphics subset" in e for e in errors), errors)

    def test_a_fourth_width_is_refused(self):
        errors = self.breach(cb.STYLESHEET, "@media (max-width: 600px) {\n    .p {\n        top: 0;\n    }\n}\n")
        self.assertTrue(any("a width the chrome does not declare" in e for e in errors), errors)

    def test_a_width_query_that_hides_is_refused(self):
        text = "@media (max-width: 599px) {\n    .bar {\n        display: none;\n    }\n}\n"
        errors = self.breach(cb.STYLESHEET, text)
        self.assertTrue(any("a width query hides" in e for e in errors), errors)

    def test_a_width_spelled_outside_the_stylesheet_is_refused(self):
        errors = self.breach("crates/ambre-chrome/src/sidebar.rs", "fn narrow() { w.match_media(\"(max-width: 599px)\"); }\n")
        self.assertTrue(any("a width spelled outside the stylesheet" in e for e in errors), errors)

    def test_a_panel_claiming_a_modal_role_is_refused(self):
        text = 'view! { <div class="sort" role="dialog" aria-label="Sort" /> }\n'
        errors = self.breach("crates/ambre-trame/src/chrome/sort_dialog.rs", text)
        self.assertTrue(any("claiming a modal role" in e for e in errors), errors)
        self.assertEqual(self.breach(cb.MODAL_OWNER, 'view! { <section role="dialog" /> }\n'), [])

    def test_a_hidden_or_unordered_pipe_is_refused(self):
        for text, said in (
            ('fn create() {\n    for (k, v) in [("tabindex", "-1")] {}\n}\n', "leave the tab order"),
            ('fn create() {\n    t.set_attribute("aria-hidden", "true");\n    ("tabindex", "0");\n}\n', "hidden"),
        ):
            errors = self.breach(cb.PIPE, text)
            self.assertTrue(any(said in e for e in errors), (text, errors))
        commented = '// NOT `aria-hidden`: the pipe is the entry point.\nfn create() { ("tabindex", "0"); }\n'
        self.assertEqual(self.breach(cb.PIPE, commented), [])

    def test_the_real_tree_is_clean(self):
        self.assertEqual(self.run_checks(cb.ROOT), [])

    def test_the_scratch_tree_is_clean(self):
        import tempfile

        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(self.run_checks(scratch(tmp)), [])

    def test_a_test_module_declared_under_a_second_attribute_is_test_code(self):
        import tempfile

        with tempfile.TemporaryDirectory() as tmp:
            root = scratch(tmp)
            lib = '#[cfg(test)]\n#[cfg(not(target_arch = "wasm32"))]\nmod input_tests;\n'
            write(root, "crates/ambre-prose/src/lib.rs", lib)
            write(root, "crates/ambre-prose/src/input_tests.rs", "fn t(v: &mut V) { v.scroll_y += 5.0; }\n")
            self.assertEqual(self.run_checks(root), [])

    def test_a_sibling_test_file_declared_through_a_path_is_test_code(self):
        import tempfile

        engine = 'fn s() -> &str { "Untitled" }\n'
        with tempfile.TemporaryDirectory() as tmp:
            root = scratch(tmp)
            landing = '#[cfg(test)]\n#[path = "landing_tests.rs"]\nmod tests;\n'
            write(root, "crates/ambre-app/src/landing.rs", landing)
            write(root, "crates/ambre-app/src/landing_tests.rs", engine)
            write(root, "crates/ambre-app/src/doc_list.rs", '#[path = "doc_list_rows.rs"]\nmod rows;\n')
            write(root, "crates/ambre-app/src/doc_list_rows.rs", engine)
            errors = [e for e in self.run_checks(root) if "composed outside" in e]
        self.assertEqual(len(errors), 1, errors)
        self.assertIn("doc_list_rows.rs", errors[0])

    def test_a_name_composed_outside_its_type_is_refused(self):
        for line in ('let t = format!("Untitled - {label}");\n', 'let n = name.unwrap_or("Untitled");\n'):
            errors = self.breach("crates/ambre-app/src/landing.rs", line)
            self.assertTrue(any("composed outside" in e for e in errors), (line, errors))

    def test_a_frame_placeholder_or_a_comment_stays_free(self):
        text = '// An unnamed card shows "Untitled".\nlet l = "Untitled frame";\n'
        self.assertEqual(self.breach("crates/ambre-toile/src/chrome/choosers.rs", text), [])

    def test_a_composed_name_file_spelling_no_placeholder_is_an_error_not_a_pass(self):
        errors = self.breach(cb.COMPOSED_NAME, "pub struct ComposedName(String);\n")
        self.assertTrue(any("holds nothing" in e for e in errors), errors)

    FORM = (
        "pub struct State;\npub enum Msg { Typed(String) }\n"
        "impl State {\n    pub fn update(&mut self, msg: Msg) -> Vec<Ask> { match msg {} }\n}\n"
    )

    def test_a_form_of_plain_rust_is_free(self):
        text = "// Its view holds it in an `RwSignal` of leptos.\n" + self.FORM
        self.assertEqual(self.breach("crates/ambre-trame/src/ui/filter_form_state.rs", text), [])

    def test_a_form_that_names_the_toolkit_or_the_browser_is_refused(self):
        for line in (
            "use leptos::prelude::*;\n",
            "use super::*;\nfn f(s: RwSignal<State>) {}\n",
            "fn f(s: Signal<State>) {}\n",
            "fn f(on: Callback<Msg>) {}\n",
            "fn f(e: web_sys::Event) {}\n",
        ):
            errors = self.breach("crates/ambre-trame/src/ui/filter_form_state.rs", line + self.FORM)
            self.assertEqual(len([e for e in errors if "decisions name" in e]), 1, (line, errors))

    def test_a_form_without_one_of_its_items_is_refused(self):
        for gone, item in (("struct State", "struct State"), ("enum Msg", "enum Msg"), ("fn update", "fn update")):
            text = self.FORM.replace(gone, gone + "d")
            errors = self.breach("crates/ambre-trame/src/ui/filter_form_state.rs", text)
            self.assertTrue(any(f"no `{item}`" in e for e in errors), (item, errors))

    def test_a_message_outside_a_form_file_is_refused(self):
        errors = self.breach("crates/ambre-trame/src/chrome/filter.rs", self.FORM)
        self.assertTrue(any("outside a `*_form_state.rs`" in e for e in errors), errors)

    def test_a_form_declared_for_the_browser_alone_is_refused(self):
        import tempfile

        with tempfile.TemporaryDirectory() as tmp:
            root = scratch(tmp)
            write(root, "crates/ambre-trame/src/lib.rs", '#[cfg(target_arch = "wasm32")]\npub mod chrome;\n')
            write(root, "crates/ambre-trame/src/chrome/mod.rs", "mod filter_form_state;\n")
            write(root, "crates/ambre-trame/src/chrome/filter_form_state.rs", self.FORM)
            errors = self.run_checks(root)
        self.assertTrue(any("browser alone" in e for e in errors), errors)

    def test_a_test_attribute_on_a_statement_does_not_end_the_read(self):
        text = 'fn f() {\n    #[cfg(test)]\n    let x = 1;\n}\nfn g() -> &str { "Untitled" }\n'
        errors = self.breach("crates/ambre-toile/src/ui/view/driver.rs", text)
        self.assertTrue(any("composed outside" in e for e in errors), errors)

    def test_a_fourth_artefact_on_the_page_is_refused(self):
        page = (
            '<link data-trunk rel="rust" />\n<link data-trunk rel="rust" href="../ambre-sync/Cargo.toml" data-type="worker" />\n'
            '<link data-trunk rel="rust" href="../ambre-call/Cargo.toml" data-type="worker" />\n'
        )
        self.assertEqual([e for e in self.breach(cb.PAGE, page) if "wasm artefacts" in e], [])
        two = '<link data-trunk rel="rust" />\n<link data-trunk rel="rust" href="../ambre-sync/Cargo.toml" data-type="worker" />\n'
        for text in (page + '<link data-trunk rel="rust" href="../macro/Cargo.toml" />\n', two, '<link data-trunk rel="rust" />\n'):
            errors = self.breach(cb.PAGE, text)
            self.assertTrue(any("wasm artefacts" in e for e in errors), (text, errors))


class ServiceWorker(CrateBoundaries):
    """`ARCH-145`, `ARCH-146`: the page copies one shim that answers no fetch,
    loads no code, holds no key and reads no data."""

    def test_the_shim_passes(self):
        self.assertEqual(self.breach(cb.SERVICE_WORKER, SHIM), [])

    def test_a_fetch_a_wasm_a_key_or_a_payload_is_refused(self):
        for line in (
            'self.addEventListener("fetch", (e) => e.respondWith(r));',
            "fetch('/api');",
            'importScripts("ambre.js");',
            "WebAssembly.instantiate(bytes);",
            "crypto.subtle.importKey(k);",
            "indexedDB.open('keys');",
            "const text = event.data.text();",
            'self.addEventListener("message", (e) => e);',
        ):
            errors = self.breach(cb.SERVICE_WORKER, SHIM + line + "\n")
            self.assertTrue(any("service worker reaches" in e for e in errors), (line, errors))

    def test_a_push_that_raises_nothing_is_refused(self):
        """`PUSH-028`: no notification on a push, or a page that drops the visible-only rule."""
        silent = 'self.addEventListener("push", (event) => {});\n// showNotification(\n'
        self.assertTrue(any("raises no notification" in e for e in self.breach(cb.SERVICE_WORKER, silent)))
        quiet = self.breach(cb.PUSH_PAGE, "fn o(o: &Init) { o.set_user_visible_only(false); }\n")
        self.assertTrue(any("visible-only" in e for e in quiet), quiet)

    def test_a_long_worker_or_a_second_one_or_no_copy_is_refused(self):
        long = SHIM + "// a line\n" * cb.WORKER_LINES
        self.assertTrue(any("lines, above" in e for e in self.breach(cb.SERVICE_WORKER, long)))
        second = self.breach("crates/ambre-belt/src/proof/other.js", "navigator.serviceWorker.register(u);\n")
        self.assertTrue(any("second script" in e for e in second), second)
        page = '<link data-trunk rel="rust" />\n'
        self.assertTrue(any("does not copy" in e for e in self.breach(cb.PAGE, page)))
