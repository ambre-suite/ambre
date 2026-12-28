// ambre-chrome/src/typed_key.rs
// ============================================================================
// The key of a keyboard event, unless an input method took it.
//
// An input method for Japanese, Chinese or Korean composes a word over several
// keys. The Enter that accepts a word, the arrows that walk its candidates and
// the Escape that drops it reach the page too. A field that acts on them posts
// half a comment. `clippy.toml` forbids `KeyboardEvent::key` elsewhere, so no
// field forgets the check.
// ============================================================================

/// The code every browser gives a key an input method took. Safari ends the
/// composition before it sends the key, and this code alone marks it.
const INPUT_METHOD_CODE: u32 = 229;

/// The code of Enter. A keyboard of Android composes every plain word, and an
/// Enter it leaves to the page keeps this code.
const ENTER_CODE: u32 = 13;

/// The name of the key `ev` reports, or `Process` for a key an input method
/// took (`CHROME-711`). `Process` is the name the DOM gives such a key, and no
/// field and no chord acts on it.
#[expect(
    clippy::disallowed_methods,
    reason = "the one reader of the raw name, behind the check"
)]
pub fn typed_key(ev: &web_sys::KeyboardEvent) -> String {
    let code = ev.key_code();
    if code == INPUT_METHOD_CODE || (ev.is_composing() && code != ENTER_CODE) {
        "Process".to_owned()
    } else {
        ev.key()
    }
}
