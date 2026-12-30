//! The browser-driven belt (`ambre-spec-testing.md` section 4).
//!
//! The wasm tier runs one crate's tests inside a page that the harness builds.
//! It boots no application: no Logic thread, no Sync worker, no canvas. This
//! belt serves the Trunk build of the whole application and opens it in a
//! headless Chrome through WebDriver. It drives it as a user does: with the
//! pointer, the keyboard, a file and a download.
//!
//! It reads what the user would read: the page, the live region a screen
//! reader hears, a toast, a downloaded file. It reaches no internal state, so
//! a test here holds what no test below the page can hold.
//!
//! Every test is behind the `browser` feature. `just test-browser` builds the
//! application, starts chromedriver and runs them.

/// The account keys of the home screen.
#[cfg(test)]
mod account;
/// A document whose Logic thread is busy.
#[cfg(test)]
mod busy;
/// A call between two browsers, through the SFU.
#[cfg(test)]
mod call;
/// The screenshots of the shared chrome, beside its mockup.
#[cfg(test)]
mod chrome_shots;
/// The converter modules, fetched on demand.
#[cfg(test)]
mod converter;
/// The content policy of the page.
#[cfg(test)]
mod csp;
/// The deletion of an account that shares documents.
#[cfg(test)]
mod deletion;
/// The WebDriver client the belt drives a browser with.
#[cfg(test)]
mod driver;
/// The frame loop behind a modal and at rest.
#[cfg(test)]
mod frame;
/// The computed style of each primitive of the gallery page.
#[cfg(test)]
mod gallery;
/// The gate between a relay and its database.
#[cfg(test)]
mod gate;
/// One IME composition cycle in Prose and in Trame.
#[cfg(test)]
mod ime;
/// Murmure: two users in one channel.
#[cfg(test)]
mod murmure;
/// The seed of a Murmure channel, sent through the application.
#[cfg(test)]
mod murmure_seed;
/// The screenshots of Murmure, beside its mockup.
#[cfg(test)]
mod murmure_shots;
/// What a page takes while its document opens.
#[cfg(test)]
mod opening;
/// The page under test: its server, its browser and its downloads.
#[cfg(test)]
mod page;
/// The call proofs on a receiver of real hardware.
#[cfg(test)]
mod proof;
/// A Prose document.
#[cfg(test)]
mod prose;
/// The identity provider of the loopback.
#[cfg(test)]
mod provider;
/// What a member who may only read a document can do on its page.
#[cfg(test)]
mod reader;
/// The relay binary, run as a deployment runs it.
#[cfg(test)]
mod relay;
/// The built application, served as a deployment serves it.
#[cfg(test)]
mod serve;
/// The signed-in devices of an account, across two browsers.
#[cfg(test)]
mod sessions;
/// The settings of a user across two devices.
#[cfg(test)]
mod settings;
/// The local store of the browser.
#[cfg(test)]
mod store;
/// The handshake probe of the web front: a client that offers the hybrid group alone.
#[cfg(test)]
mod tls_front;
/// A Toile board.
#[cfg(test)]
mod toile;
/// A Trame document.
#[cfg(test)]
mod trame;
/// A Trame spreadsheet, edited end to end.
#[cfg(test)]
mod trame_grid;
/// The trash and the copy of a document.
#[cfg(test)]
mod trash;
/// The edits a relay did not take.
#[cfg(test)]
mod unsent;
/// The named versions of a document.
#[cfg(test)]
mod versions;
