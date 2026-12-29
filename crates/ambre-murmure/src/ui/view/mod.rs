//! The canvas view of a Murmure message region (the Murmure message list
//! spec).
//!
//! It paints the message list of what the pane shows, on any drawing
//! surface. It opens no document: the channel the sidebar selects binds what
//! it shows. The channel is the content canvas, and the thread is a canvas of
//! its own in the panel. Both read one set of lists, which the content canvas
//! fills from the page's queue.
//!
//! The page hands it the pane, the name of a member and the time as closures.
//! So the view holds no signal, and a host test drives it with plain values.

/// The bar of the main actions of a message.
mod bar;
/// The fetch, the pictures and the upload of the files of the messages.
mod files;
/// The focus of the list, the targets of a key or a pointer, and the retries.
mod focus;
/// The keys, pointer events, clipboard and paste the view takes.
mod input;
/// The row a list rests on for a link the page followed.
mod linked;
/// The commands the view sends, its outbox and its clock.
mod outbox;
/// What the page hands a region.
mod page_reads;
/// The repaint plan and the painting of the canvas.
mod painting;
/// The view of a message region: its lists, its scroll and its pages.
mod state;
/// The touch and pointer gestures of the list.
mod touch;

pub use bar::{BAR_TALL, Pointing, RowBar};
pub use page_reads::{PageReads, SaveFile};
pub use state::{CHANNEL_CANVAS, MurmureView, THREAD_CANVAS, WindowWidth};

use crate::ui::list::ListOf;
use state::AT_FRACTION;
use state::AtLatest;
use state::Drag;
use state::PageStep;
use state::Press;
use state::REVEAL_SLACK;
use state::Repaint;
use state::Rest;
use state::RestRow;
use state::Reveal;
use state::down;
use state::on_screen;
