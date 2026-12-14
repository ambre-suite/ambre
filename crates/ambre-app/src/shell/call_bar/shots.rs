//! The hook the Murmure shots press to follow a participant, behind `chrome-gallery`.
//! Present is the one way in once it lands; no release build carries the hook.

use super::*;
use ambre_murmure::ui::call_float::Following;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;

/// Sets `window.__ambreFollow(name)`: it follows the participant of that display name, and
/// a `null` name follows nobody.
pub(super) fn follow_by_name(relay: MurmureRelay, following: RwSignal<Following>) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let hook = Closure::<dyn Fn(Option<String>)>::new(move |name: Option<String>| {
        let found = name.and_then(|name| {
            crate::call_volumes::participants()
                .get_untracked()
                .into_iter()
                .find(|user| relay.member_name(*user).is_some_and(|n| n.as_str() == name))
        });
        following.set(found.map_or(Following::Free, Following::Presenter));
    });
    let _ = js_sys::Reflect::set(
        &window,
        &"__ambreFollow".into(),
        hook.as_ref().unchecked_ref(),
    );
    hook.forget();
}
