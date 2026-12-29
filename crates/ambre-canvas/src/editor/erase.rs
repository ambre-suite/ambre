//! The deletion of a word beside the caret.

use ambre_core::StepDirection;
use ambre_draw::Brush;
use parley::PlainEditorDriver;

/// Delete the selection, else the text up to the stop of a caret move by word
/// (`CANVAS-118`). The move reads the line as it is drawn, so in a
/// right-to-left word the stop before the caret is on its right.
pub(super) fn word(drv: &mut PlainEditorDriver<'_, Brush>, direction: StepDirection) {
    let held = *drv.editor.raw_selection();
    if !held.is_collapsed() {
        return drv.delete_selection();
    }
    let at = held.focus().index();
    let back = direction == StepDirection::Backward;
    let is_beyond = |to: usize| if back { to < at } else { to > at };
    let mut to = at;
    // The first side is the one of a left-to-right word.
    for is_left in [back, !back] {
        if is_left {
            drv.select_word_left();
        } else {
            drv.select_word_right();
        }
        to = drv.editor.raw_selection().focus().index();
        if is_beyond(to) {
            break;
        }
        drv.move_to_byte(at);
    }
    // A line break parts two paragraphs, and only a caret that touches it
    // takes it.
    let text = drv.editor.raw_text();
    let to = if back {
        let line = text.get(..at).and_then(|head| head.rfind('\n'));
        to.max(line.map_or(0, |line| line + 1))
    } else {
        let line = text.get(at..).and_then(|tail| tail.find('\n'));
        to.min(line.map_or(text.len(), |line| at + line))
    };
    if is_beyond(to) {
        drv.select_byte_range(at.min(to), at.max(to));
        return drv.delete_selection();
    }
    drv.move_to_byte(at);
    if back {
        drv.backdelete();
    } else {
        drv.delete();
    }
}
