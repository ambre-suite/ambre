//! The handle in the margin beside a block
//! (`features/ambre-spec-prose-block-moves.md section 4`).
//!
//! It holds the pointer from the press to the release and hands each step to
//! the view, which knows the blocks. One element serves every block, so a
//! drag keeps the pointer while the page scrolls under it.

use ambre_core::{Point, Px, View};
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast as _;

use super::ProseSignals;
use super::overlay::{Shape, hex, overlay, overlay_box};
use crate::message::BlockId;
use crate::ui::block_handle::{HANDLE, HandleStep};
use crate::ui::paint::PAPER;

/// How far the pointer goes before a press is a drag, in screen pixels.
const SLOP: Px<View> = Px::<View>::new(4.0);

/// The room between the pointer and the picture of the block, in screen pixels.
const GHOST_GAP: Px<View> = Px::<View>::new(14.0);

/// The height of the line of that picture, and the size of its text.
const GHOST_LINE: Px<View> = Px::<View>::new(18.0);
const GHOST_FONT: Px<View> = Px::<View>::new(13.0);

/// A press on the handle that has not ended.
#[derive(Clone, Copy)]
struct Pressed {
    block: BlockId,
    from: Point<Px<View>>,
    held: Held,
}

/// What a press is, so far.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Held {
    /// It opens the menu unless the pointer moves.
    Press,
    /// It drags the block.
    Drag,
}

/// The handle of the block under the pointer (`PROSE-UI-724`). A drag moves
/// the block (`PROSE-UI-725`), and a press opens its menu (`PROSE-UI-714`).
///
/// The keyboard and a screen reader reach the same commands by their chords,
/// the panel and the palette, so the Tab key passes the handle.
#[component]
pub fn ProseBlockHandle(signals: ProseSignals) -> impl IntoView {
    let pressed = StoredValue::new(None::<Pressed>);
    let send = move |step| signals.handle_steps.update(|steps| steps.push(step));
    let on_canvas = move |ev: &web_sys::PointerEvent| {
        let origin = signals.canvas_origin.get_untracked();
        Point::new(
            Px::<View>::new(ev.client_x() as f32 - origin.x.get()),
            Px::<View>::new(ev.client_y() as f32 - origin.y.get()),
        )
    };
    let down = move |ev: web_sys::PointerEvent| {
        ev.prevent_default();
        let Some(handle) = signals.handle.get_untracked() else {
            return;
        };
        if ev.button() != 0 {
            return;
        }
        let button = ev
            .current_target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok());
        if let Some(button) = button {
            let _ = button.set_pointer_capture(ev.pointer_id());
        }
        pressed.set_value(Some(Pressed {
            block: handle.block,
            from: on_canvas(&ev),
            held: Held::Press,
        }));
    };
    let moved = move |ev: web_sys::PointerEvent| {
        let Some(mut press) = pressed.get_value() else {
            return;
        };
        let at = on_canvas(&ev);
        if press.held == Held::Press {
            let (dx, dy) = (at.x - press.from.x, at.y - press.from.y);
            if Px::<View>::new(dx.get().hypot(dy.get())) < SLOP {
                return;
            }
            press.held = Held::Drag;
            pressed.set_value(Some(press));
            send(HandleStep::Grab(press.block));
        }
        send(HandleStep::Over(at));
    };
    let up = move |_| {
        let Some(press) = pressed.try_update_value(Option::take).flatten() else {
            return;
        };
        send(match press.held {
            Held::Drag => HandleStep::Drop,
            Held::Press => {
                let at = signals.handle.get_untracked().map_or(press.from, |h| h.at);
                let (width, height) = HANDLE;
                HandleStep::Menu(press.block, Point::new(at.x + width / 4.0, at.y + height))
            }
        });
    };
    let lost = move |_| {
        if pressed
            .try_update_value(Option::take)
            .flatten()
            .is_some_and(|press| press.held == Held::Drag)
        {
            send(HandleStep::Cancel);
        }
    };
    let at = move || {
        let origin = signals.canvas_origin.get();
        let handle = signals.handle.get()?;
        Some((
            format!("{}px", origin.x.get() + handle.at.x.get()),
            format!("{}px", origin.y.get() + handle.at.y.get()),
        ))
    };
    view! {
        <button
            r#type="button"
            class="ambre-block-handle"
            tabindex="-1"
            style=("--prose-ink", hex(PAPER.ink))
            style:visibility=move || signals.handle.with(Option::is_none).then_some("hidden")
            style:left=move || at().map(|(left, _)| left)
            style:top=move || at().map(|(_, top)| top)
            aria-haspopup="menu"
            aria-label=ambre_commands::tr!("Block: drag to move, press for the menu")
            title=ambre_commands::tr!("Block: drag to move, press for the menu")
            on:mousedown=move |ev| ev.prevent_default()
            on:pointerdown=down
            on:pointermove=moved
            on:pointerup=up
            on:pointercancel=lost
        >
            <svg viewBox="0 0 14 14" fill="currentColor" aria-hidden="true">
                <path d="M4 2h2v2H4zM8 2h2v2H8zM4 6h2v2H4zM8 6h2v2H8zM4 10h2v2H4zM8 10h2v2H8z" />
            </svg>
        </button>
        {move || ghost(signals)}
    }
}

/// The veil over the dragged block, and its picture. The picture hangs below
/// the pointer and beside it, so the line of the landing place stays in sight
/// (`PROSE-UI-726`).
fn ghost(signals: ProseSignals) -> Option<AnyView> {
    let ghost = signals.ghost.get()?;
    let at = Point::new(ghost.at.x + GHOST_GAP, ghost.at.y + GHOST_GAP);
    let words = ghost.words.into_any();
    let picture = overlay_box(
        "ambre-block-ghost",
        at,
        Shape::Line(GHOST_LINE, GHOST_FONT),
        words,
    );
    let veils = ghost.from.into_iter().map(|(at, size)| {
        overlay_box("ambre-prose-band-veil", at, Shape::Box(size), ().into_any())
    });
    let shown = veils.chain([picture]).collect();
    Some(overlay(signals, ghost.canvas, shown))
}
