//! The loader: the one way the Logic thread runs a conversion.
//!
//! In the browser, [`Converter::load`] instantiates the module bytes the Sync
//! worker fetched and checked, one module per family. The loader reads no
//! format: a family that joins the list changes the request types and its
//! engine, never this file. Every import of the module is a trap, so the
//! module computes on its own memory and reaches nothing else (`ARCH-079`).
//! On the host the engine is linked in, and the loader calls it in place.
//! Both paths encode the request and decode the answer, so the host tier runs
//! the interface the browser runs.

use ambre_core::{ConverterFamily, ConverterModule, Payload};

use crate::{Conversion, ConvertError, Converted, EncodedAnswer, EncodedRequest};

/// A loaded converter module, ready to run the conversions of its family one
/// at a time.
pub struct Converter {
    family: ConverterFamily,
    inner: Inner,
}

/// Where the engine runs.
enum Inner {
    /// The engine is linked into this build: the host.
    #[cfg(all(not(target_arch = "wasm32"), feature = "engine"))]
    Linked,
    /// The engine runs in a module instantiated from fetched bytes.
    #[cfg(all(target_arch = "wasm32", feature = "loader"))]
    Fetched(wasm::Instance),
}

impl Converter {
    /// The converter of `family` that `module` holds. The bytes must already
    /// be checked against the build's digest of that family: the Sync worker
    /// checks them before they reach the Logic thread (`ARCH-080`).
    ///
    /// On the host every engine is linked in and the bytes are not read.
    ///
    /// # Errors
    ///
    /// [`ConvertError::Stopped`] when the browser refuses to compile or
    /// instantiate the bytes, or when the module imports anything but a
    /// function. [`ConvertError::Absent`] on a host build without the engine.
    pub fn load(
        family: ConverterFamily,
        module: &Payload<ConverterModule>,
    ) -> Result<Self, ConvertError> {
        #[cfg(all(target_arch = "wasm32", feature = "loader"))]
        {
            wasm::Instance::new(module).map(|instance| Self {
                family,
                inner: Inner::Fetched(instance),
            })
        }
        #[cfg(all(not(target_arch = "wasm32"), feature = "engine"))]
        {
            let _ = module;
            Ok(Self {
                family,
                inner: Inner::Linked,
            })
        }
        #[cfg(not(any(
            all(target_arch = "wasm32", feature = "loader"),
            all(not(target_arch = "wasm32"), feature = "engine")
        )))]
        {
            let _ = (family, module);
            Err(ConvertError::Absent)
        }
    }

    /// The family this converter serves.
    #[must_use]
    pub const fn family(&self) -> ConverterFamily {
        self.family
    }

    /// The bytes the module's memory spans now, or `None` on the host, where
    /// the engine runs in the process's own heap. A WebAssembly memory grows
    /// and never shrinks, so after a large decode the converter thread drops
    /// the instance and loads another (`ARCH-099`).
    #[must_use]
    pub fn footprint(&self) -> Option<ambre_core::Count<ambre_core::Octets>> {
        match self.inner {
            #[cfg(all(not(target_arch = "wasm32"), feature = "engine"))]
            Inner::Linked => None,
            #[cfg(all(target_arch = "wasm32", feature = "loader"))]
            Inner::Fetched(ref instance) => Some(instance.footprint()),
        }
    }

    /// A fresh instance of the same module, at the span of its first load:
    /// the one way to give back a memory that grew. The browser compiled
    /// the bytes once, at [`Converter::load`]: this call instantiates the
    /// compiled module again, and compiles nothing (`ARCH-125`).
    ///
    /// # Errors
    ///
    /// [`ConvertError::Stopped`] when the browser refuses the instance, a
    /// memory it cannot allocate above all.
    pub fn renew(&self) -> Result<Self, ConvertError> {
        match self.inner {
            #[cfg(all(not(target_arch = "wasm32"), feature = "engine"))]
            Inner::Linked => Ok(Self {
                family: self.family,
                inner: Inner::Linked,
            }),
            #[cfg(all(target_arch = "wasm32", feature = "loader"))]
            Inner::Fetched(ref instance) => instance.again().map(|instance| Self {
                family: self.family,
                inner: Inner::Fetched(instance),
            }),
        }
    }

    /// Run one conversion and read its answer.
    ///
    /// # Errors
    ///
    /// | Error | When |
    /// | :--- | :--- |
    /// | [`ConvertError::Refused`] | the converter refused, in its own words |
    /// | [`ConvertError::Stopped`] | the module trapped |
    /// | [`ConvertError::Malformed`] | the answer does not decode |
    /// | [`ConvertError::OtherFamily`] | the conversion is of another family, and never reaches the module |
    pub fn convert(&self, conversion: &Conversion) -> Result<Converted, ConvertError> {
        if conversion.family() != self.family {
            return Err(ConvertError::OtherFamily {
                held: self.family,
                asked: conversion.family(),
            });
        }
        let request = crate::encode_request(conversion)?;
        crate::decode_answer(&self.answer(&request)?)
    }

    /// The answer bytes the engine wrote for `request`.
    fn answer(
        &self,
        request: &Payload<EncodedRequest>,
    ) -> Result<Payload<EncodedAnswer>, ConvertError> {
        // A build with neither half holds no `Inner` at all, and the match
        // below has no arm: such a converter cannot be built.
        #[cfg(not(any(
            all(target_arch = "wasm32", feature = "loader"),
            all(not(target_arch = "wasm32"), feature = "engine")
        )))]
        let _ = request;
        match self.inner {
            #[cfg(all(not(target_arch = "wasm32"), feature = "engine"))]
            Inner::Linked => Ok(crate::engine::run(request)),
            #[cfg(all(target_arch = "wasm32", feature = "loader"))]
            Inner::Fetched(ref instance) => instance.run(request),
        }
    }
}

#[cfg(all(target_arch = "wasm32", feature = "loader"))]
mod wasm {
    //! The module as a WebAssembly instance of the Logic worker.
    //!
    //! Compiled and instantiated synchronously. The Logic thread blocks on its
    //! queues and runs no browser event loop. A worker may compile a module of
    //! any size synchronously.

    use std::rc::Rc;

    use js_sys::{Array, ArrayBuffer, Function, Object, Reflect, Uint8Array, WebAssembly};
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::{JsCast, JsValue};

    use ambre_core::{ConverterModule, Payload};

    use crate::{ConvertError, EncodedAnswer, EncodedRequest};

    /// The instance, its memory, and the trap its imports call. The compiled
    /// module and its imports stay, so a fresh instance compiles nothing.
    pub(super) struct Instance {
        module: WebAssembly::Module,
        imports: Object,
        exports: Object,
        memory: WebAssembly::Memory,
        /// Held so the trap outlives every call into the module, and shared
        /// with each fresh instance of it.
        trap: Rc<Closure<dyn Fn() -> Result<(), JsValue>>>,
    }

    /// The words of a JavaScript error, or a fixed text for a value that
    /// carries none.
    fn words(error: &JsValue) -> String {
        error
            .dyn_ref::<js_sys::Error>()
            .map(|e| String::from(e.message()))
            .or_else(|| error.as_string())
            .unwrap_or_else(|| "an error with no message".to_owned())
    }

    fn stopped(error: JsValue) -> ConvertError {
        ConvertError::Stopped(words(&error))
    }

    impl Instance {
        pub(super) fn new(bytes: &Payload<ConverterModule>) -> Result<Self, ConvertError> {
            let module = WebAssembly::Module::new(&Uint8Array::from(bytes.as_bytes()).into())
                .map_err(stopped)?;
            let trap: Closure<dyn Fn() -> Result<(), JsValue>> = Closure::new(|| {
                Err(js_sys::Error::new("the converter module may not call out").into())
            });
            let imports = Object::new();
            for import in WebAssembly::Module::imports(&module).iter() {
                let field =
                    |name: &str| Reflect::get(&import, &JsValue::from_str(name)).map_err(stopped);
                let (namespace, name, kind) = (field("module")?, field("name")?, field("kind")?);
                if kind.as_string().as_deref() != Some("function") {
                    return Err(ConvertError::Stopped(format!(
                        "the module imports a {} it may not hold",
                        kind.as_string().unwrap_or_default()
                    )));
                }
                let table = match Reflect::get(&imports, &namespace).map_err(stopped)? {
                    table if table.is_object() => table,
                    _ => {
                        let table: JsValue = Object::new().into();
                        Reflect::set(&imports, &namespace, &table).map_err(stopped)?;
                        table
                    }
                };
                Reflect::set(&table, &name, trap.as_ref()).map_err(stopped)?;
            }
            Self::instantiate(module, imports, Rc::new(trap))
        }

        /// A fresh instance of the compiled module, under the same imports.
        pub(super) fn again(&self) -> Result<Self, ConvertError> {
            Self::instantiate(
                self.module.clone(),
                self.imports.clone(),
                Rc::clone(&self.trap),
            )
        }

        fn instantiate(
            module: WebAssembly::Module,
            imports: Object,
            trap: Rc<Closure<dyn Fn() -> Result<(), JsValue>>>,
        ) -> Result<Self, ConvertError> {
            let instance = WebAssembly::Instance::new(&module, &imports).map_err(stopped)?;
            let exports = instance.exports();
            let memory = Reflect::get(&exports, &JsValue::from_str("memory"))
                .map_err(stopped)?
                .dyn_into::<WebAssembly::Memory>()
                .map_err(|_| ConvertError::Stopped("the module exports no memory".to_owned()))?;
            Ok(Self {
                module,
                imports,
                exports,
                memory,
                trap,
            })
        }

        /// Call the export `name` with `args`, and read its result as an
        /// address or a length.
        fn call(&self, name: &str, args: &Array) -> Result<u32, ConvertError> {
            let function = Reflect::get(&self.exports, &JsValue::from_str(name))
                .map_err(stopped)?
                .dyn_into::<Function>()
                .map_err(|_| ConvertError::Stopped(format!("the module exports no `{name}`")))?;
            let value = function.apply(&JsValue::NULL, args).map_err(stopped)?;
            // An `i32` result reads as a negative number past 2 GiB; the
            // module's addresses and lengths are unsigned.
            Ok(value.as_f64().map_or(0, |n| n as i64 as u32))
        }

        /// The bytes the module's memory spans now.
        pub(super) fn footprint(&self) -> ambre_core::Count<ambre_core::Octets> {
            // The length of the buffer alone: no view over it is built.
            ambre_core::Count::of(
                self.memory
                    .buffer()
                    .unchecked_into::<ArrayBuffer>()
                    .byte_length() as usize,
            )
        }

        /// Write `request` into the module, run it, and copy the answer out.
        pub(super) fn run(
            &self,
            request: &Payload<EncodedRequest>,
        ) -> Result<Payload<EncodedAnswer>, ConvertError> {
            let request = request.as_bytes();
            let len = u32::try_from(request.len())
                .map_err(|_| ConvertError::Stopped("the request is past 4 GiB".to_owned()))?;
            let at = self.call("input_reserve", &Array::of1(&len.into()))?;
            // The view is taken after the call: a reserve may grow the
            // memory, which detaches an older view.
            self.window(at, len)?.copy_from(request);
            self.call("run", &Array::new())?;
            let at = self.call("output_ptr", &Array::new())?;
            let len = self.call("output_len", &Array::new())?;
            Ok(Payload::new(self.window(at, len)?.to_vec()))
        }

        /// The `len` bytes of the module's memory at `at`, refused past its
        /// end: a copy into a shorter view would panic the Logic thread.
        fn window(&self, at: u32, len: u32) -> Result<Uint8Array, ConvertError> {
            let memory = Uint8Array::new(&self.memory.buffer());
            match at.checked_add(len) {
                Some(end) if end <= memory.length() => Ok(memory.subarray(at, end)),
                _ => Err(ConvertError::Stopped(
                    "the module named bytes past its memory".to_owned(),
                )),
            }
        }
    }
}

/// The loader in the browser, on modules written by hand.
#[cfg(all(test, target_arch = "wasm32", feature = "loader"))]
#[path = "loader_wasm_tests.rs"]
mod wasm_tests;
