use super::*;
use wasm_bindgen_test::wasm_bindgen_test;

/// A page sounds once it holds the lock of the origin. While another page holds
/// it, this one shows its alert and waits, and it sounds once the other gives the lock back. A
/// ring that ends gives the lock back.
#[wasm_bindgen_test]
async fn a_page_sounds_only_while_it_holds_the_turn() {
    let settle = || super::super::a_moment();
    let context = web_sys::AudioContext::new().expect("a context");
    let holds = |context: &web_sys::AudioContext| {
        TONE.with(|slot| {
            *slot.borrow_mut() = Some(Tone {
                context: context.clone(),
                release: None,
            });
        });
        take_turn(context.clone(), super::super::page::now());
    };
    let other = js_sys::Function::new_with_args(
        "name",
        "return new Promise((held) => navigator.locks.request(name, () => \
           new Promise((free) => { globalThis.beltFree = free; held(); })));",
    );
    let taken = other.call1(&JsValue::NULL, &LOCK.into()).expect("a lock");
    let _ = wasm_bindgen_futures::JsFuture::from(js_sys::Promise::from(taken)).await;
    holds(&context);
    settle().await;
    assert!(!sounds(), "another page sounds");

    let free = js_sys::Reflect::get(&js_sys::global(), &"beltFree".into()).expect("a function");
    let _ = js_sys::Function::from(free).call0(&JsValue::NULL);
    settle().await;
    assert!(sounds(), "the turn came");

    silence();
    let next = web_sys::AudioContext::new().expect("a context");
    holds(&next);
    settle().await;
    assert!(sounds(), "the ring before gave the turn back");
    silence();
}
