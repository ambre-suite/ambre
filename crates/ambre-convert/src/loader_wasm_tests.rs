//! The loader in the browser, on modules written by hand: what it refuses,
//! and what a call out of the module becomes (`ARCH-079`).

use wasm_bindgen_test::wasm_bindgen_test;

use super::*;

wasm_bindgen_test::wasm_bindgen_test_configure!(run_in_browser);

/// `(module (import "env" "m" (memory 1)))`: a module that asks for a
/// memory of the page.
const IMPORTS_A_MEMORY: &[u8] = &[
    0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00, // magic, version
    0x02, 0x0a, 0x01, 0x03, b'e', b'n', b'v', 0x01, b'm', 0x02, 0x00, 0x01,
];

/// A module whose `input_reserve` calls the function it imports, then
/// answers 0. It exports its memory, as the converter does.
const CALLS_OUT: &[u8] = &[
    0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00, // magic, version
    // types: () -> (), (i32) -> (i32)
    0x01, 0x09, 0x02, 0x60, 0x00, 0x00, 0x60, 0x01, 0x7f, 0x01, 0x7f,
    // import env.f, type 0
    0x02, 0x09, 0x01, 0x03, b'e', b'n', b'v', 0x01, b'f', 0x00, 0x00,
    // one function, type 1
    0x03, 0x02, 0x01, 0x01, // one page of memory
    0x05, 0x03, 0x01, 0x00, 0x01, // exports: memory, input_reserve
    0x07, 0x1a, 0x02, 0x06, b'm', b'e', b'm', b'o', b'r', b'y', 0x02, 0x00, 0x0d, b'i', b'n', b'p',
    b'u', b't', b'_', b'r', b'e', b's', b'e', b'r', b'v', b'e', 0x00, 0x01,
    // code: call 0; i32.const 0; end
    0x0a, 0x08, 0x01, 0x06, 0x00, 0x10, 0x00, 0x41, 0x00, 0x0b,
];

fn module(bytes: &[u8]) -> Payload<ConverterModule> {
    Payload::new(bytes.to_vec())
}

#[wasm_bindgen_test]
fn a_module_that_imports_a_memory_is_refused() {
    assert!(matches!(
        Converter::load(ConverterFamily::Tables, &module(IMPORTS_A_MEMORY)),
        Err(ConvertError::Stopped(_))
    ));
}

#[wasm_bindgen_test]
fn a_call_out_of_the_module_traps_into_an_error() {
    let converter = Converter::load(ConverterFamily::Tables, &module(CALLS_OUT))
        .expect("a function import loads");
    let answer = converter.convert(&crate::Conversion::WriteCsv {
        records: Vec::new(),
        delimiter: crate::CsvDelimiter::COMMA,
    });
    assert!(
        matches!(&answer, Err(ConvertError::Stopped(words)) if words.contains("may not call out")),
        "{answer:?}"
    );
}

#[wasm_bindgen_test]
fn the_footprint_is_the_span_of_the_module_memory() {
    let converter = Converter::load(ConverterFamily::Tables, &module(CALLS_OUT))
        .expect("a function import loads");
    assert_eq!(
        converter.footprint(),
        Some(ambre_core::Count::new(64 * 1024))
    );
}

/// The boards module as `scripts/converter_build.py` writes it: the bytes
/// the Sync worker fetches. `just test-wasm` builds it before this test.
const BOARDS: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../target/converter/ambre-convert-boards.wasm"
));

/// The Miro fixture the host tests of Toile read.
const MIRO: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../ambre-toile/src/logic/interop/fixtures/miro_board.json"
));

/// `ARCH-133`: the built boards module reads the Miro fixture under
/// the trap of every import. A labelled shape, a coloured sticky note and
/// a connector bound at both ends come back, as the host engine reads them.
#[wasm_bindgen_test]
fn the_miro_fixture_reads_through_the_built_boards_module() {
    use ambre_core::index::Pos;

    use crate::boards::{BoardKind, BoardNode, BoardPaint};

    let converter =
        Converter::load(ConverterFamily::Boards, &module(BOARDS)).expect("the boards module loads");
    let answer = converter.convert(&crate::Conversion::ReadBoard {
        data: Payload::new(MIRO.to_vec()),
    });
    let Ok(crate::Converted::Board(bytes)) = answer else {
        panic!("the boards module answers a board: {answer:?}");
    };
    let board = crate::boards::decode_board(&bytes).expect("a board decodes");
    let items: Vec<_> = (1..)
        .map_while(|n| board.get(Pos::<BoardNode>::new(n)))
        .collect();
    let words = |kind: fn(&BoardKind) -> bool| -> Vec<&str> {
        items
            .iter()
            .filter(|item| kind(&item.kind))
            .filter_map(|item| item.text.as_ref().map(|t| t.body.as_str()))
            .collect()
    };
    assert!(
        words(|k| matches!(k, BoardKind::Shape(_))).contains(&"Action"),
        "a labelled shape"
    );
    assert!(
        items
            .iter()
            .any(|item| item.kind == BoardKind::Sticky
                && matches!(item.fill, BoardPaint::Solid { .. })),
        "a coloured sticky note"
    );
    assert!(
        board
            .links
            .iter()
            .any(|link| link.from.is_some() && link.to.is_some()),
        "a connector bound at both ends"
    );
}

/// `ARCH-133`: the built boards module reads the Figma fixture under
/// the trap of every import, and keeps its frames and their words.
#[wasm_bindgen_test]
fn the_figma_fixture_reads_through_the_built_boards_module() {
    use ambre_core::index::Pos;

    use crate::boards::{BoardKind, BoardNode};

    const FIGMA: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../ambre-toile/src/logic/interop/fixtures/figma_board.json"
    ));
    let converter =
        Converter::load(ConverterFamily::Boards, &module(BOARDS)).expect("the boards module loads");
    let answer = converter.convert(&crate::Conversion::ReadBoard {
        data: Payload::new(FIGMA.to_vec()),
    });
    let Ok(crate::Converted::Board(bytes)) = answer else {
        panic!("the boards module answers a board: {answer:?}");
    };
    let board = crate::boards::decode_board(&bytes).expect("a board decodes");
    let items: Vec<_> = (1..)
        .map_while(|n| board.get(Pos::<BoardNode>::new(n)))
        .collect();
    assert!(
        items
            .iter()
            .any(|item| matches!(item.kind, BoardKind::Frame(_))),
        "a frame"
    );
    assert!(
        items
            .iter()
            .filter_map(|item| item.text.as_ref())
            .any(|text| text.body.as_str() == "Ship the import"),
        "the words of the sticky note"
    );
}

#[wasm_bindgen_test]
fn bytes_that_are_no_module_are_refused() {
    assert!(matches!(
        Converter::load(ConverterFamily::Tables, &module(b"not wasm")),
        Err(ConvertError::Stopped(_))
    ));
}
