//! A WebDriver client, as small as the belt needs (W3C WebDriver, level 2).
//!
//! It starts a driver, opens one headless browser session, and speaks the
//! handful of commands a test uses: navigate, run a script, perform input
//! actions. Each call is one HTTP request with a JSON body.
//!
//! Two engines answer: Chrome through chromedriver, and Firefox through
//! geckodriver under the Cargo feature `firefox`. A feature, not a variable,
//! picks the engine. So a test that the other engine cannot drive is marked
//! ignored at compile time, and the runner reports it as ignored.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;

/// The browser engine a build of the belt drives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    /// Chrome through chromedriver: the default.
    Chrome,
    /// Firefox through geckodriver: the Cargo feature `firefox`.
    Firefox,
}

impl Engine {
    /// The engine this build of the belt drives.
    pub const fn current() -> Self {
        if cfg!(feature = "firefox") {
            Self::Firefox
        } else {
            Self::Chrome
        }
    }
}

/// The chromedriver binary: `CHROMEDRIVER`, or `chromedriver` on the path.
fn chromedriver() -> String {
    std::env::var("CHROMEDRIVER").unwrap_or_else(|_| "chromedriver".into())
}

/// The geckodriver binary: `GECKODRIVER`, or `geckodriver` on the path.
fn geckodriver() -> String {
    std::env::var("GECKODRIVER").unwrap_or_else(|_| "geckodriver".into())
}

/// A free local port, picked by binding to port 0.
fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .expect("a free local port")
}

/// What a failed wait reports of the page: where it is, what the live region
/// and the toasts say, and which element holds the focus. It adds the text of
/// each field shown, and the buttons that are off. A password stays out.
const SNAPSHOT: &str = "const t = s => [...document.querySelectorAll(s)].map(e => e.textContent); \
    const f = document.activeElement; \
    return { url: location.href, isolated: self.crossOriginIsolated, live: t('.ambre-a11y-live'), toasts: t('[role=status]'), \
      focus: f ? f.tagName + '.' + f.className : null, \
      fields: [...document.querySelectorAll('input:not([type=password])')].filter(e => e.offsetParent) \
        .map(e => e.className + '=' + e.value), \
      off: [...document.querySelectorAll('button:disabled')].filter(e => e.offsetParent) \
        .map(e => e.textContent), \
      body: document.body.innerText.slice(0, 2000) };";

/// The capabilities of a headless Chrome that downloads into `downloads`. `BELT_CHROME_ARGS`
/// adds its words to the arguments, after the ones below: Chrome keeps the last value of a
/// switch given twice.
pub(crate) fn chrome_capabilities(downloads: &Path) -> Value {
    let mut options = json!({
        "args": [
            "--headless=new",
            "--no-sandbox",
            "--disable-dev-shm-usage",
            "--window-size=1280,800",
            "--enable-unsafe-swiftshader",
            "--use-angle=swiftshader",
            "--disable-features=BackForwardCache",
            // A call test captures the fake camera and microphone, with no prompt.
            "--use-fake-device-for-media-stream",
            "--use-fake-ui-for-media-stream",
            // A call test plays a tone through an audio context, with no gesture.
            "--autoplay-policy=no-user-gesture-required",
            // The belt finds the chrome by its English words. The page boots
            // in the browser's language without a hint (`SETTINGS-033`), so
            // the browser names English whatever the machine runs.
            "--lang=en-US",
        ],
        "prefs": {
            "intl.accept_languages": "en-US",
            "download.default_directory": downloads.display().to_string(),
            "download.prompt_for_download": false,
        },
    });
    if let Ok(extra) = std::env::var("BELT_CHROME_ARGS")
        && let Some(args) = options["args"].as_array_mut()
    {
        args.extend(extra.split_whitespace().map(|word| json!(word)));
    }
    if let Ok(binary) = std::env::var("BELT_CHROME") {
        options["binary"] = json!(binary);
    }
    json!({
        "capabilities": { "alwaysMatch": {
            "browserName": "chrome",
            "goog:chromeOptions": options,
            "goog:loggingPrefs": { "browser": "ALL" },
        }}
    })
}

/// The capabilities of a headless Firefox that downloads into `downloads`.
///
/// Headless Firefox on Linux creates its WebGL2 context through the X display
/// in `DISPLAY`. Without one it has no GL driver and the canvas never boots,
/// so `just test-browser-firefox` runs under a virtual display.
fn firefox_capabilities(downloads: &Path) -> Value {
    let mut options = json!({
        "args": ["-headless"],
        "prefs": {
            // The belt finds the chrome by its English words, as for Chrome.
            "intl.accept_languages": "en-US",
            "intl.locale.requested": "en-US",
            // geckodriver serves no log endpoint: the console goes to the
            // standard output instead, which `collect_lines` reads.
            "devtools.console.stdout.content": true,
            // A download lands in `downloads` with no dialog.
            "browser.download.folderList": 2,
            "browser.download.dir": downloads.display().to_string(),
            "browser.download.useDownloadDir": true,
            "browser.download.always_ask_before_handling_new_types": false,
            "browser.download.alwaysOpenPanel": false,
            "browser.download.manager.showWhenStarting": false,
            // Firefox has no `clipboard-read` permission to grant. This test
            // preference is its counterpart: a script reads the clipboard
            // without a paste prompt, as a granted Chrome does.
            "dom.events.testing.asyncClipboard": true,
            // The first run would otherwise open a tab of its own beside the
            // page under test.
            "browser.startup.homepage_override.mstone": "ignore",
            "datareporting.policy.dataSubmissionEnabled": false,
            // A call test captures the fake camera and microphone, with no prompt. The two
            // grants are a real permission, which `media.navigator.permission.disabled` is
            // not. A page without it gets one ICE candidate on the default route, behind an
            // mDNS name. That candidate cannot pair with the loopback address of the SFU.
            "media.navigator.streams.fake": true,
            // A capture of the screen skips the picker of Firefox: the belt takes the first
            // screen, the X display of `xvfb-run`.
            "media.navigator.permission.disabled": true,
            "permissions.default.camera": 1,
            "permissions.default.microphone": 1,
            // Firefox gathers no loopback candidate by default.
            "media.peerconnection.ice.loopback": true,
            // A call test plays a tone through an audio context, with no gesture.
            "media.autoplay.default": 0,
            "media.autoplay.block-webaudio": false,
        },
    });
    if let Ok(binary) = std::env::var("BELT_FIREFOX") {
        options["binary"] = json!(binary);
    }
    json!({
        "capabilities": { "alwaysMatch": {
            "browserName": "firefox",
            "moz:firefoxOptions": options,
            // The session answers the address of its WebDriver BiDi socket,
            // through which `Browser::preload` reaches each new document.
            "webSocketUrl": true,
        }}
    })
}

/// The most lines [`Printed::rest`] keeps.
const REST_LINES: usize = 40;

/// What Firefox and its driver print on their two streams.
#[derive(Default)]
struct Printed {
    /// The console lines of the page since the last read.
    console: Vec<String>,
    /// The last other lines. A browser that dies says why there, and its
    /// driver answers no more than a lost connection.
    rest: VecDeque<String>,
}

impl Printed {
    /// Keeps `line` with the lines of its kind.
    fn keep(&mut self, line: String) {
        if line.starts_with("console.") || line.starts_with("JavaScript ") {
            self.console.push(line);
            return;
        }
        if self.rest.len() == REST_LINES {
            self.rest.pop_front();
        }
        self.rest.push_back(line);
    }
}

/// Keeps each line Firefox prints on `stream`, until the stream closes with
/// the driver.
fn collect_lines(stream: impl Read + Send + 'static, printed: Arc<Mutex<Printed>>) {
    std::thread::spawn(move || {
        for line in BufReader::new(stream).lines().map_while(Result::ok) {
            if let Ok(mut lines) = printed.lock() {
                lines.keep(line);
            }
        }
    });
}

/// An open WebDriver BiDi socket of a Firefox session.
type Bidi =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

/// One running driver and the one session it holds.
pub struct Browser {
    http: reqwest::Client,
    session: String,
    process: Child,
    engine: Engine,
    /// What Firefox and its driver printed.
    printed: Arc<Mutex<Printed>>,
    /// The address of the WebDriver BiDi socket the session answered: Firefox
    /// alone asks for one.
    bidi_url: Option<String>,
    /// The BiDi socket once a script was preloaded through it. It stays open
    /// with the session, so no driver drops a script it added on this socket.
    bidi: Mutex<Option<Bidi>>,
}

impl Browser {
    /// Starts the driver of [`Engine::current`], and opens a headless browser
    /// that downloads into `downloads`.
    pub async fn start(downloads: &Path) -> Self {
        Self::start_with(downloads, |_| ()).await
    }

    /// As [`Browser::start`], with the capabilities changed by `adjust` before the session
    /// opens. A proof on a desktop opens a Chrome with a window and its GPU this way.
    pub async fn start_with(downloads: &Path, adjust: impl FnOnce(&mut Value)) -> Self {
        let port = free_port();
        let engine = Engine::current();
        let printed = Arc::new(Mutex::new(Printed::default()));
        let mut process = match engine {
            Engine::Chrome => Command::new(chromedriver())
                .arg(format!("--port={port}"))
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .expect("start chromedriver: set CHROMEDRIVER, or put it on the path"),
            // Two pages in one test run two drivers at once. So Firefox picks
            // its own BiDi port instead of the default 9222, and the session
            // answers it. A port picked here could be the one of the driver:
            // Firefox then quits 5 s after its start (run 51550968416).
            Engine::Firefox => Command::new(geckodriver())
                .arg(format!("--port={port}"))
                .arg("--websocket-port=0")
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .expect("start geckodriver: set GECKODRIVER, or put it on the path"),
        };
        if let Some(out) = process.stdout.take() {
            collect_lines(out, Arc::clone(&printed));
        }
        if let Some(err) = process.stderr.take() {
            collect_lines(err, Arc::clone(&printed));
        }
        // The driver and the page are both local: no proxy stands between.
        let http = reqwest::Client::builder()
            .no_proxy()
            .build()
            .expect("an HTTP client");
        let root = format!("http://127.0.0.1:{port}");
        let deadline = Instant::now() + Duration::from_secs(20);
        while http.get(format!("{root}/status")).send().await.is_err() {
            assert!(Instant::now() < deadline, "the driver did not answer");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let mut caps = match engine {
            Engine::Chrome => chrome_capabilities(downloads),
            Engine::Firefox => firefox_capabilities(downloads),
        };
        adjust(&mut caps);
        let resp = post(&http, &format!("{root}/session"), &caps).await;
        let id = resp["sessionId"]
            .as_str()
            .unwrap_or_else(|| panic!("no session: {resp}"));
        let bidi_url = resp["capabilities"]["webSocketUrl"]
            .as_str()
            .map(str::to_owned);
        let browser = Self {
            http,
            session: format!("{root}/session/{id}"),
            process,
            engine,
            printed,
            bidi_url,
            bidi: Mutex::new(None),
        };
        if engine == Engine::Firefox {
            // Chrome takes its window size as an argument. Headless Firefox
            // takes it from the window rect.
            browser
                .command("window/rect", &json!({ "width": 1280, "height": 800 }))
                .await;
        }
        browser
    }

    async fn command(&self, path: &str, body: &Value) -> Value {
        post(&self.http, &format!("{}/{path}", self.session), body).await
    }

    async fn get(&self, path: &str) -> Value {
        let url = format!("{}/{path}", self.session);
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .unwrap_or_else(|e| panic!("{url}: {e}"));
        reply_value(&url, &resp.text().await.expect("a WebDriver reply"))
    }

    /// The engine this browser runs.
    pub fn engine(&self) -> Engine {
        self.engine
    }

    /// Loads `url` and waits for the document to load.
    pub async fn goto(&self, url: &str) {
        self.command("url", &json!({ "url": url })).await;
    }

    /// The tabs of this browser, in no order.
    pub async fn tabs(&self) -> Vec<String> {
        let tabs = self.get("window/handles").await;
        tabs.as_array()
            .into_iter()
            .flatten()
            .filter_map(|tab| tab.as_str().map(str::to_owned))
            .collect()
    }

    /// Drives `tab` from now on, one that [`Self::tabs`] named.
    pub async fn show_tab(&self, tab: &str) {
        self.command("window", &json!({ "handle": tab })).await;
    }

    /// Runs `body` as a function of `args` in the page, and answers its result.
    pub async fn script(&self, body: &str, args: Value) -> Value {
        self.command("execute/sync", &json!({ "script": body, "args": args }))
            .await
    }

    /// Runs `body` until it calls its last argument, and answers what it passed.
    pub async fn script_async(&self, body: &str, args: Value) -> Value {
        self.command("execute/async", &json!({ "script": body, "args": args }))
            .await
    }

    /// Polls `body` until it answers a value that is neither null nor false,
    /// and answers that value. Fails with `what` past `timeout`.
    pub async fn wait_for(&self, what: &str, body: &str, timeout: Duration) -> Value {
        let deadline = Instant::now() + timeout;
        loop {
            let v = self.script(body, json!([])).await;
            if !v.is_null() && v != Value::Bool(false) {
                return v;
            }
            if Instant::now() >= deadline {
                let seen = self.script(SNAPSHOT, json!([])).await;
                let lines = self.console().await;
                panic!(
                    "timed out waiting for {what}; the page showed {seen}; its console said:\n{}",
                    lines.join("\n")
                );
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    /// Performs input `actions`, then releases every key and button they hold.
    pub async fn perform(&self, actions: Value) {
        self.command("actions", &json!({ "actions": actions }))
            .await;
    }

    /// The console lines the page logged since the last call.
    pub async fn console(&self) -> Vec<String> {
        match self.engine {
            Engine::Chrome => {
                let console = self.command("se/log", &json!({ "type": "browser" })).await;
                console
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|l| l["message"].as_str().map(str::to_owned))
                    .collect()
            }
            Engine::Firefox => self
                .printed
                .lock()
                .map(|mut lines| std::mem::take(&mut lines.console))
                .unwrap_or_default(),
        }
    }

    /// The viewport as the screen shows it, as PNG bytes (W3C Take
    /// Screenshot). Both engines serve it.
    pub async fn screenshot(&self) -> Vec<u8> {
        use base64::Engine as _;

        let shot = self.get("screenshot").await;
        let data = shot.as_str().expect("a screenshot");
        base64::engine::general_purpose::STANDARD
            .decode(data)
            .expect("a base64 screenshot")
    }

    /// Sends one DevTools Protocol command to the page's target, through the
    /// driver's Chrome extension, and answers its result. Chrome alone speaks
    /// it: a test that needs it is ignored under the feature `firefox`.
    pub async fn cdp(&self, method: &str, params: Value) -> Value {
        assert_eq!(
            self.engine,
            Engine::Chrome,
            "{method}: the DevTools Protocol is Chrome's; gate the test on the feature `firefox`"
        );
        self.command(
            "goog/cdp/execute",
            &json!({ "cmd": method, "params": params }),
        )
        .await
    }

    /// Runs `source` in each document the page loads from now on, before any
    /// script of that document. Chrome takes it through the DevTools Protocol.
    /// Firefox takes it through WebDriver BiDi, `script.addPreloadScript`,
    /// which runs it in the realm of the page.
    pub async fn preload(&self, source: &str) {
        match self.engine {
            Engine::Chrome => {
                self.cdp(
                    "Page.addScriptToEvaluateOnNewDocument",
                    json!({ "source": source }),
                )
                .await;
            }
            Engine::Firefox => self.bidi_preload(source).await,
        }
    }

    /// Adds `source` as a preload script of the session, through its BiDi
    /// socket, and fails unless the browser confirms it.
    async fn bidi_preload(&self, source: &str) {
        let url = self
            .bidi_url
            .as_deref()
            .expect("the Firefox session answered no BiDi socket: ask for `webSocketUrl`");
        let held = self.bidi.lock().map(|mut b| b.take()).unwrap_or_default();
        let mut socket = match held {
            Some(socket) => socket,
            None => {
                tokio_tungstenite::connect_async(url)
                    .await
                    .unwrap_or_else(|e| panic!("{url}: {e}"))
                    .0
            }
        };
        let id = 1;
        let command = json!({
            "id": id,
            "method": "script.addPreloadScript",
            "params": { "functionDeclaration": format!("() => {{ {source} }}") },
        });
        socket
            .send(Message::text(command.to_string()))
            .await
            .unwrap_or_else(|e| panic!("{url}: {e}"));
        // The socket may carry events before the reply: the reply is the
        // message that names the command's id.
        loop {
            let message = socket
                .next()
                .await
                .unwrap_or_else(|| panic!("{url}: the socket closed before the reply"))
                .unwrap_or_else(|e| panic!("{url}: {e}"));
            let Message::Text(text) = message else {
                continue;
            };
            let reply: Value =
                serde_json::from_str(&text).unwrap_or_else(|_| panic!("{url}: {text}"));
            if reply["id"] != json!(id) {
                continue;
            }
            assert_eq!(reply["type"], json!("success"), "{url}: {reply}");
            break;
        }
        if let Ok(mut held) = self.bidi.lock() {
            *held = Some(socket);
        }
    }

    /// Sets a permission of the page's origin (WebDriver Permissions).
    ///
    /// Firefox knows neither clipboard permission. Its session reads and
    /// writes the clipboard through a preference instead
    /// (`firefox_capabilities`), so there is nothing to grant.
    pub async fn permit(&self, name: &str) {
        if self.engine == Engine::Firefox && matches!(name, "clipboard-read" | "clipboard-write") {
            return;
        }
        self.command(
            "permissions",
            &json!({ "descriptor": { "name": name }, "state": "granted" }),
        )
        .await;
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        // Killing the driver orphans the browser and leaves its profile on
        // disk. So the session is closed first: the driver then quits the
        // browser and removes the profile. `Drop` cannot await, so the request
        // is written by hand.
        if let Some((addr, path)) = self
            .session
            .strip_prefix("http://")
            .and_then(|rest| rest.split_once('/'))
        {
            use std::io::Write;
            if let Ok(mut stream) = std::net::TcpStream::connect(addr) {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
                let request =
                    format!("DELETE /{path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
                if stream.write_all(request.as_bytes()).is_ok() {
                    let _ = stream.read_to_end(&mut Vec::new());
                }
            }
        }
        let _ = self.process.kill();
        let _ = self.process.wait();
        if std::thread::panicking()
            && let Ok(lines) = self.printed.lock()
            && !lines.rest.is_empty()
        {
            let rest: Vec<&str> = lines.rest.iter().map(String::as_str).collect();
            eprintln!("the last lines of the browser:\n{}", rest.join("\n"));
        }
    }
}

/// Posts `body` and answers the `value` of the reply. An error reply fails.
async fn post(http: &reqwest::Client, url: &str, body: &Value) -> Value {
    let resp = http
        .post(url)
        .header("content-type", "application/json")
        .body(body.to_string())
        .send()
        .await
        .unwrap_or_else(|e| panic!("{url}: {e}"));
    let text = resp.text().await.expect("a WebDriver reply");
    reply_value(url, &text)
}

/// The `value` of the reply `text` to `url`. An error reply fails.
fn reply_value(url: &str, text: &str) -> Value {
    let reply: Value = serde_json::from_str(text).unwrap_or_else(|_| panic!("{url}: {text}"));
    let value = reply.get("value").cloned().unwrap_or(Value::Null);
    if let Some(error) = value.get("error") {
        panic!("{url}: {error}: {}", value["message"]);
    }
    value
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "driver_tests.rs"]
mod tests;
