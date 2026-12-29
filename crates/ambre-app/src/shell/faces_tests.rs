//! The faces a test lays the chrome out with. A width then reads the same on
//! each machine.

use wasm_bindgen::prelude::*;

/// The faces a page is laid out with, whatever fonts the machine has.
/// Each has the name the stylesheet asks for, its file and its weight.
const FACES: &[(&str, &str, &str)] = &[
    ("Ambre Look", "NotoSans-Regular", "400"),
    ("Ambre Look", "NotoSans-Medium", "500"),
    ("Ambre Look", "NotoSans-Bold", "700"),
    ("Ambre Look Mono", "DejaVuSansMono", "400"),
];

/// `css` with the faces of the platform replaced by [`FACES`].
pub(super) fn faced(css: &str) -> String {
    css.replace("system-ui", "\"Ambre Look\"")
        .replace("ui-monospace", "\"Ambre Look Mono\"")
}

/// Load [`FACES`]. A page read before that would be measured in another font.
pub(super) async fn load_faces() {
    let load = js_sys::Function::new_with_args(
        "faces",
        "return Promise.all(faces.map(async ([name, file, weight]) => {
           const known = [...document.fonts].some(
             (face) => face.family.includes(name) && face.weight === weight);
           if (known) return;
           const face = new FontFace(name, `url(/fonts/${file}.ttf)`, { weight });
           document.fonts.add(await face.load());
         })).then(() => document.fonts.ready);",
    );
    let faces: js_sys::Array = FACES
        .iter()
        .map(|&(name, file, weight)| {
            let face = [name, file, weight].map(JsValue::from_str);
            js_sys::Array::from_iter(face.iter())
        })
        .collect();
    let loading = load.call1(&JsValue::NULL, &faces).unwrap();
    wasm_bindgen_futures::JsFuture::from(loading.unchecked_into::<js_sys::Promise>())
        .await
        .expect("the test server holds the faces");
}
