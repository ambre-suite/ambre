//! page builds (`ARCH-108`). It spawns real workers, so it needs a shared
//! memory: the threaded build of `just test-wasm` alone compiles it.

use wasm_bindgen_test::wasm_bindgen_test;

use super::*;
use crate::copy_task::{Copied, CopyTarget, CopyTask};

wasm_bindgen_test::wasm_bindgen_test_configure!(run_in_browser);

/// The sections of a module of one page of memory, up to its code: the
/// four exports of a converter module (`ARCH-079`).
const HEAD: &[u8] = &[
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
];

/// A `run` that does nothing. The answer is three bytes at 1 KiB, past
/// the request, which a data segment writes: `Ok(Converted::File)` of an
/// empty file. So each job answers `Ok`, whatever shape a table answer
/// takes.
const ANSWERS: &[u8] = &[
    0x0a, 0x14, 0x04, 0x04, 0x00, 0x41, 0x00, 0x0b, 0x02, 0x00, 0x0b, 0x05, 0x00, 0x41, 0x80, 0x08,
    0x0b, 0x04, 0x00, 0x41, 0x03, 0x0b, // data: the answer at 1 KiB
    0x0b, 0x0a, 0x01, 0x00, 0x41, 0x80, 0x08, 0x0b, 0x03, 0x00, 0x01, 0x00,
];

/// A `run` that loops for ever: a job that never ends, so its thread
/// stops answering with its queues open.
const SPINS: &[u8] = &[
    0x0a, 0x18, 0x04, 0x04, 0x00, 0x41, 0x00, 0x0b, 0x07, 0x00, 0x03, 0x40, 0x0c, 0x00, 0x0b, 0x0b,
    0x04, 0x00, 0x41, 0x00, 0x0b, 0x04, 0x00, 0x41, 0x00, 0x0b,
];

/// The module of [`HEAD`] with the code section `code`.
fn module(code: &[u8]) -> Payload<ConverterModule> {
    Payload::new([HEAD, code].concat())
}

/// How one job ended, as the Logic worker saw it.
#[derive(Debug, PartialEq)]
enum Outcome {
    Answered,
    Failed(ConvertError),
}

fn job(ticket: u64, conversion: Conversion) -> Job {
    Job {
        ticket: Seq::new(ticket),
        owner: JobOwner::Prose(Id::from_bytes([1; 16])),
        work: Work::Convert(conversion),
    }
}

fn table_job(ticket: u64) -> Job {
    job(
        ticket,
        Conversion::WriteCsv {
            records: Vec::new(),
            delimiter: ambre_convert::CsvDelimiter::COMMA,
        },
    )
}

/// Send `job`, then park on the Logic bell until a pass takes answers,
/// as the Logic thread's loop does.
fn run(
    offload: &mut Offload,
    waiter: &ambre_bus::conduit::Waiter,
    job: Job,
) -> Vec<(u64, Outcome)> {
    if let Err((ticket, _, failure)) = offload.send(job) {
        return vec![(ticket.get(), Outcome::Failed(failure))];
    }
    loop {
        let at = now();
        let answers = offload.take_answers(at);
        if !answers.is_empty() {
            return answers
                .into_iter()
                .map(|(ticket, _, answer)| {
                    let outcome = answer.map_or_else(Outcome::Failed, |_| Outcome::Answered);
                    (ticket.get(), outcome)
                })
                .collect();
        }
        let Some(left) = offload.wake_in(at) else {
            return Vec::new();
        };
        waiter.wait_at_most(left);
    }
}

/// The Logic worker's side. The first thread answers a job, then spins
/// in the next one past a short deadline. The worker then spawns the
/// next thread, loads the module again, and the next job lands there.
fn logic_worker(bell: &Doorbell, threads: ConverterThreads) -> (Vec<(u64, Outcome)>, bool) {
    let Some(waiter) = bell.bind() else {
        return (Vec::new(), false);
    };
    let mut offload = Offload::started(threads);
    // The first job spawns the first thread (`ARCH-112`).
    offload.start();
    let loaded = offload
        .load(ConverterFamily::Tables, module(ANSWERS))
        .is_ok()
        && offload.load(ConverterFamily::Markup, module(SPINS)).is_ok();
    let mut seen = run(&mut offload, &waiter, table_job(1));
    // The first thread is up: a short deadline holds it lost quickly.
    let mut offload = offload.with_deadline(TimeSpan::new(500.0));
    let html = Conversion::ReadHtml {
        html: String::new(),
    };
    seen.extend(run(&mut offload, &waiter, job(2, html)));
    // The next thread starts as the first did, under the production
    // deadline of the family it runs.
    let mut offload = offload.with_deadline(answer_deadline(ConverterFamily::Tables));
    let reloaded = !offload.holds(ConverterFamily::Tables)
        && offload
            .load(ConverterFamily::Tables, module(ANSWERS))
            .is_ok();
    seen.extend(run(&mut offload, &waiter, table_job(3)));
    (seen, loaded && reloaded)
}

/// Build the spawner as the page does, run [`logic_worker`] on a
/// Logic worker, and wait for what it saw. `None` when the Logic worker
/// did not spawn or did not end.
async fn boot_and_run() -> Option<(Vec<(u64, Outcome)>, bool)> {
    let logic_bell = Doorbell::new();
    let threads = ConverterThreads::on_demand(ConverterSpawner::over_threads(logic_bell.clone()));
    let logic = wasm_thread::Builder::new()
        .name("logic".to_owned())
        .spawn(move || logic_worker(&logic_bell, threads))
        .ok()?;
    logic.join_async().await.ok()
}

/// `ARCH-108`: a converter thread that spins in a job is held lost past
/// the deadline, and that job fails as unavailable. The Logic worker
/// spawns the next thread through the spawner the page builds. The page's
/// thread creates that worker, and the next job lands on it, once the
/// module loads again.
#[wasm_bindgen_test]
async fn a_lost_thread_is_spawned_again_from_the_logic_worker_and_lands_the_next_job() {
    let seen = vec![
        (1, Outcome::Answered),
        (2, Outcome::Failed(ConvertError::Absent)),
        (3, Outcome::Answered),
    ];
    assert_eq!(
        boot_and_run().await,
        Some((seen, true)),
        "the first thread answers, then is held lost, and the next one answers"
    );
}

/// Copy a new document of `doc_type` on the converter thread, step by step as
/// the Logic worker does. The read comes first, then the write
/// with the task the read gave back.
///
/// # Errors
/// The step that failed.
fn copy_over_threads(
    offload: &mut Offload,
    waiter: &ambre_bus::conduit::Waiter,
    doc_type: ambre_core::DocType,
) -> Result<(), String> {
    let blank = || crate::DocState::new(doc_type).ok_or("no document");
    let peer = ambre_core::PeerId::new(7);
    // A root no schema names travels too. The nodes of a tree take new
    // identifiers, so two whole documents never read the same.
    let words = |state: &crate::DocState| state.crdt().get_map("words").get_deep_value();
    let source = blank()?;
    source
        .crdt()
        .get_map("words")
        .insert("greeting", "Hello")
        .map_err(|error| error.to_string())?;
    source.crdt().commit();
    let mut task = Box::new(CopyTask {
        doc_type,
        source: source.export_snapshot(),
        signers: Vec::new(),
        reader: Id::from_bytes([7; 16]),
        pictures: Vec::new(),
        target: None,
    });
    loop {
        let job = Job {
            ticket: Seq::new(9),
            owner: JobOwner::Copy,
            work: Work::Copy(task),
        };
        offload
            .send(job)
            .map_err(|(_, _, failure)| format!("not sent: {failure}"))?;
        let answer = loop {
            let at = now();
            if let Some((_, _, answer)) = offload.take_answers(at).pop() {
                return Err(format!("not run: {:?}", answer.err()));
            }
            if let Some(answer) = offload.take_copied().pop() {
                break answer;
            }
            waiter.wait_at_most(offload.wake_in(at).ok_or("no job in flight")?);
        };
        task = answer.task;
        match answer.copied.ok_or("not copied")? {
            Copied::Pictures(_) => {
                task.target = Some(CopyTarget {
                    peer,
                    blank: blank()?.export_snapshot(),
                });
            }
            Copied::Written { snapshot, .. } => {
                let mut copy = blank()?;
                copy.import_snapshot(&snapshot)
                    .map_err(|error| format!("not opened: {error}"))?;
                let same = words(&copy) == words(&source);
                return same.then_some(()).ok_or_else(|| "not the same".to_owned());
            }
        }
    }
}

/// Copy a document of each application from one Logic worker. `None` when
/// that worker did not spawn or did not end.
async fn copy_each() -> Option<Result<(), String>> {
    let logic_bell = Doorbell::new();
    let threads = ConverterThreads::on_demand(ConverterSpawner::over_threads(logic_bell.clone()));
    let logic = wasm_thread::Builder::new()
        .name("logic".to_owned())
        .spawn(move || {
            let waiter = logic_bell.bind().ok_or("the bell is bound")?;
            let mut offload = Offload::started(threads);
            offload.start();
            [
                ambre_core::DocType::Prose,
                ambre_core::DocType::Trame,
                ambre_core::DocType::Toile,
            ]
            .into_iter()
            .try_for_each(|doc_type| {
                copy_over_threads(&mut offload, &waiter, doc_type)
                    .map_err(|step| format!("{doc_type:?}: {step}"))
            })
        })
        .ok()?;
    logic.join_async().await.ok()
}

/// `DUP-012`: the CRDT engine runs on the converter thread of a browser. A
/// document of each application is copied there, and no module is loaded.
#[wasm_bindgen_test]
async fn a_document_of_each_application_is_copied_on_a_real_converter_thread() {
    assert_eq!(
        copy_each().await,
        Some(Ok(())),
        "each copy shows what its source shows"
    );
}
