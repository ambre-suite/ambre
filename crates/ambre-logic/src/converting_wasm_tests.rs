use wasm_bindgen_test::wasm_bindgen_test;

use super::*;
use crate::converter_thread::wasm_tests::GROWS;

wasm_bindgen_test::wasm_bindgen_test_configure!(run_in_browser);

/// `ARCH-125`: a Logic-thread instance that grew past the bound in a
/// conversion comes back at its first span after the pass, and still
/// converts. An instance under the bound keeps its memory.
#[wasm_bindgen_test]
fn a_logic_instance_grown_past_the_bound_comes_back_at_its_first_span() {
    let module = ambre_core::Payload::new(GROWS.to_vec());
    let converter = Converter::load(ConverterFamily::Tables, &module).expect("the module loads");
    let mut converters = Converters::default();
    converters.slots.insert(
        ConverterFamily::Tables,
        ConverterSlot::Ready { converter, module },
    );
    let page = Count::<ambre_core::Octets>::new(64 * 1024);
    converters.give_back();
    assert_eq!(converters.footprint(ConverterFamily::Tables), Some(page));
    let csv = ambre_convert::Conversion::WriteCsv {
        records: Vec::new(),
        delimiter: ambre_convert::CsvDelimiter::COMMA,
    };
    for _ in 0..2 {
        let converter = converters
            .ready(ConverterFamily::Tables)
            .expect("the module stays loaded");
        // The module answers no bytes, so the conversion is malformed:
        // what counts is that its `run` grew the memory.
        let _ = converter.convert(&csv);
        assert!(renews(converter.footprint()), "the run grew the memory");
        converters.give_back();
        assert_eq!(converters.footprint(ConverterFamily::Tables), Some(page));
    }
}
