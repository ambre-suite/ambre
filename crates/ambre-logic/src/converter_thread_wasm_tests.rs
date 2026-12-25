//! (`ARCH-099`).

use wasm_bindgen_test::wasm_bindgen_test;

use super::*;

wasm_bindgen_test::wasm_bindgen_test_configure!(run_in_browser);

/// A module of one page of memory whose `run` grows it by 1 100 pages,
/// past 64 MiB. Its other exports answer 0, so a conversion reads no
/// answer and fails as malformed.
pub(crate) const GROWS: &[u8] = &[
    0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00, // magic, version
    // types: (i32) -> (i32), () -> (), () -> (i32)
    0x01, 0x0d, 0x03, 0x60, 0x01, 0x7f, 0x01, 0x7f, 0x60, 0x00, 0x00, 0x60, 0x00, 0x01, 0x7f,
    // four functions
    0x03, 0x05, 0x04, 0x00, 0x01, 0x02, 0x02, // one page of memory
    0x05, 0x03, 0x01, 0x00, 0x01, // exports
    0x07, 0x3a, 0x05, 0x06, b'm', b'e', b'm', b'o', b'r', b'y', 0x02, 0x00, 0x0d, b'i', b'n', b'p',
    b'u', b't', b'_', b'r', b'e', b's', b'e', b'r', b'v', b'e', 0x00, 0x00, 0x03, b'r', b'u', b'n',
    0x00, 0x01, 0x0a, b'o', b'u', b't', b'p', b'u', b't', b'_', b'p', b't', b'r', 0x00, 0x02, 0x0a,
    b'o', b'u', b't', b'p', b'u', b't', b'_', b'l', b'e', b'n', 0x00, 0x03,
    // code: input_reserve, run (i32.const 1100; memory.grow; drop), and
    // the two outputs
    0x0a, 0x19, 0x04, 0x04, 0x00, 0x41, 0x00, 0x0b, 0x08, 0x00, 0x41, 0xcc, 0x08, 0x40, 0x00, 0x1a,
    0x0b, 0x04, 0x00, 0x41, 0x00, 0x0b, 0x04, 0x00, 0x41, 0x00, 0x0b,
];

/// The module of [`GROWS`] with another `run`. It grows the memory by
/// one page, then traps on `unreachable`: a trap in the middle of a job,
/// which leaves its memory changed.
const TRAPS: &[u8] = &[
    0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00, // magic, version
    // types: (i32) -> (i32), () -> (), () -> (i32)
    0x01, 0x0d, 0x03, 0x60, 0x01, 0x7f, 0x01, 0x7f, 0x60, 0x00, 0x00, 0x60, 0x00, 0x01, 0x7f,
    // four functions
    0x03, 0x05, 0x04, 0x00, 0x01, 0x02, 0x02, // one page of memory
    0x05, 0x03, 0x01, 0x00, 0x01, // exports
    0x07, 0x3a, 0x05, 0x06, b'm', b'e', b'm', b'o', b'r', b'y', 0x02, 0x00, 0x0d, b'i', b'n', b'p',
    b'u', b't', b'_', b'r', b'e', b's', b'e', b'r', b'v', b'e', 0x00, 0x00, 0x03, b'r', b'u', b'n',
    0x00, 0x01, 0x0a, b'o', b'u', b't', b'p', b'u', b't', b'_', b'p', b't', b'r', 0x00, 0x02, 0x0a,
    b'o', b'u', b't', b'p', b'u', b't', b'_', b'l', b'e', b'n', 0x00, 0x03,
    // code: input_reserve, run (i32.const 1; memory.grow; drop;
    // unreachable), and the two outputs
    0x0a, 0x19, 0x04, 0x04, 0x00, 0x41, 0x00, 0x0b, 0x08, 0x00, 0x41, 0x01, 0x40, 0x00, 0x1a, 0x00,
    0x0b, 0x04, 0x00, 0x41, 0x00, 0x0b, 0x04, 0x00, 0x41, 0x00, 0x0b,
];

/// A CSV write of no record, which reaches the module's `run`.
fn csv_job(ticket: u64) -> Job {
    Job {
        ticket: Seq::new(ticket),
        owner: JobOwner::Prose(Id::from_bytes([1; 16])),
        work: Work::Convert(Conversion::WriteCsv {
            records: Vec::new(),
            delimiter: ambre_convert::CsvDelimiter::COMMA,
        }),
    }
}

/// `ARCH-107`: a module that traps in the middle of a job fails that job
/// as stopped. A module the browser did not load answers the same error.
/// The thread catches the trap and lives on. Its instance loads again:
/// the page the trap left grown is gone. The next job is answered too,
/// so no job waits for ever.
#[wasm_bindgen_test]
fn a_module_that_traps_mid_job_fails_it_and_is_loaded_again() {
    let (link, ends) = converter_channels(&Doorbell::new());
    let (mut thread, _) = ConverterThread::new(ends);
    let mut offload = Offload::over(link);
    assert!(
        offload
            .load(ConverterFamily::Tables, Payload::new(TRAPS.to_vec()))
            .is_ok(),
        "the thread takes the module"
    );
    thread.serve();
    let page = Count::<Octets>::new(64 * 1024);
    assert_eq!(thread.footprint(ConverterFamily::Tables), Some(page));
    for ticket in 1..=2 {
        assert!(offload.send(csv_job(ticket)).is_ok());
        thread.serve();
        let answers = offload.take_answers(now());
        assert!(
            matches!(
                answers.as_slice(),
                [(answered, _, Err(ConvertError::Stopped(_)))] if answered.get() == ticket
            ),
            "the trapped job is answered once, as stopped"
        );
        assert_eq!(
            thread.footprint(ConverterFamily::Tables),
            Some(page),
            "the trapped instance was dropped and loaded again"
        );
    }
}

#[wasm_bindgen_test]
fn a_module_grown_past_the_bound_is_loaded_again() {
    let (link, ends) = converter_channels(&Doorbell::new());
    let (mut thread, _) = ConverterThread::new(ends);
    let mut offload = Offload::over(link);
    assert!(
        offload
            .load(ConverterFamily::Tables, Payload::new(GROWS.to_vec()))
            .is_ok(),
        "the thread takes the module"
    );
    thread.serve();
    let page = Count::<Octets>::new(64 * 1024);
    assert_eq!(thread.footprint(ConverterFamily::Tables), Some(page));
    let job = Job {
        ticket: Seq::new(1),
        owner: JobOwner::Prose(Id::from_bytes([1; 16])),
        work: Work::Convert(Conversion::WriteCsv {
            records: Vec::new(),
            delimiter: ambre_convert::CsvDelimiter::COMMA,
        }),
    };
    assert!(offload.send(job).is_ok());
    thread.serve();
    let answers = offload.take_answers(now());
    assert!(
        matches!(answers.as_slice(), [(_, _, Err(ConvertError::Malformed))]),
        "the job is answered once, as malformed: the module wrote no answer"
    );
    assert_eq!(
        thread.footprint(ConverterFamily::Tables),
        Some(page),
        "the grown instance was dropped and loaded again"
    );
}
