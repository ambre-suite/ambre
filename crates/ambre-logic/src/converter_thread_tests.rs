use super::*;

/// The deadline the JPEG decodes of these tests run under.
#[cfg(not(target_arch = "wasm32"))]
const IMAGE_DEADLINE: TimeSpan<FracMs> = answer_deadline(ConverterFamily::Images);

#[cfg(not(target_arch = "wasm32"))]
fn decode_job(ticket: u64) -> Job {
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new(&mut jpeg)
        .encode_image(&image::RgbImage::from_pixel(4, 4, image::Rgb([1, 2, 3])))
        .expect("a JPEG encodes");
    Job {
        ticket: Seq::new(ticket),
        owner: JobOwner::Prose(Id::from_bytes([1; 16])),
        work: Work::Convert(Conversion::DecodeJpeg(ambre_convert::jpeg::JpegDecode {
            data: Payload::new(jpeg),
            bound: ambre_core::Size::new(ambre_core::Px::new(8), ambre_core::Px::new(8)),
            size: ambre_core::Size::new(ambre_core::Px::new(4), ambre_core::Px::new(4)),
            turn: ambre_convert::jpeg::JpegTurn::Stored,
        })),
    }
}

/// `ARCH-102`, `ARCH-103`: the Logic thread holds at most `IN_FLIGHT` jobs on the
/// thread. The rest wait in its backlog, and each answer makes room for
/// one more, oldest first. Every job is answered once.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn jobs_past_the_flight_bound_wait_and_each_is_answered_once() {
    let (link, ends) = converter_channels(&Doorbell::new());
    let (mut thread, _) = ConverterThread::new(ends);
    let mut offload = Offload::over(link);
    offload
        .load(ConverterFamily::Images, Payload::new(Vec::new()))
        .expect("the thread takes the module");
    let total = 12u64;
    for ticket in 1..=total {
        assert!(offload.send(decode_job(ticket)).is_ok());
    }
    assert_eq!(
        Count::<JobsInFlight>::of(offload.in_flight.len()),
        IN_FLIGHT
    );
    let mut answered = Vec::new();
    while answered.len() < 12 {
        thread.serve();
        let answers = offload.take_answers(now());
        assert!(!answers.is_empty(), "the thread answers what it holds");
        for (ticket, _, answer) in answers {
            assert!(matches!(answer, Ok(Converted::Pixels(_))));
            answered.push(ticket.get());
        }
        for job in offload.release() {
            assert!(offload.send(job).is_ok());
        }
    }
    answered.sort_unstable();
    assert_eq!(answered, (1..=total).collect::<Vec<_>>());
    assert!(offload.in_flight.is_empty() && offload.backlog.is_empty());
}

/// `ARCH-101`: the converter thread runs on its own, and its answer
/// wakes a parked Logic thread. That thread waited on its own bell alone.
/// Dropping the Logic end ends the thread.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn an_answer_wakes_the_parked_logic_thread_and_the_thread_ends_with_its_link() {
    let logic_bell = Doorbell::new();
    let waiter = logic_bell
        .bind()
        .expect("the test thread binds the Logic bell");
    let (link, ends) = converter_channels(&logic_bell);
    let thread = std::thread::spawn(move || run_converter_thread(ends));
    let mut offload = Offload::over(link);
    offload
        .load(ConverterFamily::Images, Payload::new(Vec::new()))
        .expect("the thread takes the module");
    assert!(offload.send(decode_job(7)).is_ok());
    while !offload.has_answers() {
        waiter.wait();
    }
    let answers = offload.take_answers(now());
    assert!(matches!(
        answers.as_slice(),
        [(ticket, _, Ok(Converted::Pixels(_)))] if ticket.get() == 7
    ));
    drop(offload);
    assert!(thread.join().is_ok(), "the thread ends once its link drops");
}

/// `ARCH-102`: a job of a family the thread was never handed is answered
/// with a failure, never dropped.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_job_of_a_module_the_thread_lacks_is_answered_unavailable() {
    let (link, ends) = converter_channels(&Doorbell::new());
    let (mut thread, _) = ConverterThread::new(ends);
    let mut offload = Offload::over(link);
    assert!(offload.send(decode_job(1)).is_ok());
    thread.serve();
    let answers = offload.take_answers(now());
    assert!(matches!(
        answers.as_slice(),
        [(_, _, Err(ConvertError::Absent))]
    ));
}

/// The instant `millis` after the epoch of the page clock.
#[cfg(not(target_arch = "wasm32"))]
fn at(millis: f64) -> Instant<PageLoad> {
    Instant::after_epoch(TimeSpan::new(millis))
}

/// A spawner whose threads a test serves by hand: each spawn leaves the
/// new thread in `spawned`.
#[cfg(not(target_arch = "wasm32"))]
fn hand_spawner() -> (
    ConverterSpawner,
    std::sync::Arc<std::sync::Mutex<Vec<ConverterThread>>>,
) {
    let spawned = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let kept = std::sync::Arc::clone(&spawned);
    let spawner = ConverterSpawner::new(move || {
        let (link, ends) = converter_channels(&Doorbell::new());
        kept.lock()
            .expect("the test holds the lock")
            .push(ConverterThread::new(ends).0);
        Some(link)
    });
    (spawner, spawned)
}

/// `ARCH-112`: the boot spawns no thread, and a pass with nothing to
/// convert spawns none either. The first job spawns the first thread,
/// which counts against no limit: `RESPAWN_LIMIT` threads still follow it.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn the_first_thread_waits_for_the_first_job_and_counts_no_respawn() {
    let (spawner, spawned) = hand_spawner();
    let mut offload = Offload::started(ConverterThreads::on_demand(spawner));
    assert!(offload.take_answers(at(0.0)).is_empty());
    assert!(offload.release().is_empty());
    assert!(!offload.has_answers() && !offload.is_due(at(0.0)));
    assert_eq!(offload.wake_in(at(0.0)), None);
    assert!(
        spawned.lock().expect("lock").is_empty(),
        "no thread at boot"
    );
    offload.start();
    offload
        .load(ConverterFamily::Images, Payload::new(Vec::new()))
        .expect("the first thread takes the module");
    assert!(offload.send(decode_job(1)).is_ok());
    offload.start();
    assert_eq!(spawned.lock().expect("lock").len(), 1, "one first thread");
    spawned
        .lock()
        .expect("lock")
        .iter_mut()
        .for_each(ConverterThread::serve);
    assert!(matches!(
        offload.take_answers(at(0.0)).as_slice(),
        [(ticket, _, Ok(Converted::Pixels(_)))] if ticket.get() == 1
    ));
    assert_eq!(offload.respawns, Count::new(0));
    let mut clock = 0.0;
    for ticket in 2..=5 {
        offload
            .load(ConverterFamily::Images, Payload::new(Vec::new()))
            .expect("the thread takes the module");
        assert!(offload.send(decode_job(ticket)).is_ok());
        assert!(offload.take_answers(at(clock)).is_empty());
        clock += IMAGE_DEADLINE.get();
        assert_eq!(offload.take_answers(at(clock)).len(), 1);
    }
    assert_eq!(
        Count::<Respawns>::of(spawned.lock().expect("lock").len()),
        RESPAWN_LIMIT.plus(Count::new(1)),
        "the first thread and every thread spawned again"
    );
}

/// `ARCH-118`: a first spawn that fails is tried again by the next job,
/// once a job. Each try past the first counts against `RESPAWN_LIMIT`;
/// past it, each job fails at once and nothing is spawned. A job with no
/// thread fails as a module that did not load, and nothing is fatal.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_first_spawn_that_fails_is_tried_again_by_the_next_job() {
    let asked = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = std::sync::Arc::clone(&asked);
    let spawner = ConverterSpawner::new(move || {
        counted.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        None
    });
    let mut offload = Offload::started(ConverterThreads::on_demand(spawner));
    let tries = u64::from(RESPAWN_LIMIT.get()) + 1;
    for ticket in 1..=tries + 2 {
        offload.start();
        assert_eq!(
            offload.load(ConverterFamily::Images, Payload::new(Vec::new())),
            Err(ConvertError::Absent)
        );
        assert!(matches!(
            offload.send(decode_job(ticket)),
            Err((_, _, ConvertError::Absent))
        ));
        let expected = usize::try_from(ticket.min(tries)).expect("a small count");
        assert_eq!(
            asked.load(std::sync::atomic::Ordering::Relaxed),
            expected,
            "one try a job, up to the first spawn and the limit"
        );
    }
    assert_eq!(offload.respawns, RESPAWN_LIMIT);
}

/// `ARCH-118`: a first spawn that fails and a second that succeeds. The
/// second thread takes the module and answers the next job, and one
/// respawn of `RESPAWN_LIMIT` is spent.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_failed_first_spawn_then_a_thread_lands_the_next_job() {
    let (working, spawned) = hand_spawner();
    let failed_once = std::sync::atomic::AtomicBool::new(false);
    let spawner = ConverterSpawner::new(move || {
        if failed_once.swap(true, std::sync::atomic::Ordering::Relaxed) {
            working.spawn()
        } else {
            None
        }
    });
    let mut offload = Offload::started(ConverterThreads::on_demand(spawner));
    offload.start();
    assert!(matches!(
        offload.send(decode_job(1)),
        Err((_, _, ConvertError::Absent))
    ));
    offload.start();
    offload
        .load(ConverterFamily::Images, Payload::new(Vec::new()))
        .expect("the second thread takes the module");
    assert!(offload.send(decode_job(2)).is_ok());
    spawned
        .lock()
        .expect("lock")
        .iter_mut()
        .for_each(ConverterThread::serve);
    assert!(matches!(
        offload.take_answers(at(0.0)).as_slice(),
        [(ticket, _, Ok(Converted::Pixels(_)))] if ticket.get() == 2
    ));
    assert_eq!(offload.respawns, Count::new(1));
}

/// `ARCH-108`: a thread that holds a job and answers nothing for the
/// deadline fails it as unavailable. The Logic thread then spawns the
/// next thread, which holds no module: the module loads again, and the
/// next job is answered.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_job_unanswered_past_the_deadline_fails_and_the_thread_is_spawned_again() {
    let (link, _stuck) = converter_channels(&Doorbell::new());
    let (spawner, spawned) = hand_spawner();
    let mut offload = Offload::over(link).respawning(spawner);
    offload
        .load(ConverterFamily::Images, Payload::new(Vec::new()))
        .expect("the thread takes the module");
    assert!(offload.send(decode_job(1)).is_ok());
    assert!(offload.is_due(at(0.0)), "no pass dated the job yet");
    assert!(offload.take_answers(at(0.0)).is_empty());
    let just_before = IMAGE_DEADLINE.get() - 1.0;
    assert!(!offload.is_due(at(just_before)));
    assert!(offload.take_answers(at(just_before)).is_empty());
    assert!(
        offload
            .wake_in(at(just_before))
            .is_some_and(|left| left <= Duration::from_millis(1))
    );
    let answers = offload.take_answers(at(IMAGE_DEADLINE.get()));
    assert!(
        matches!(
            answers.as_slice(),
            [(ticket, _, Err(ConvertError::Absent))] if ticket.get() == 1
        ),
        "the job fails as unavailable"
    );
    assert!(
        !offload.holds(ConverterFamily::Images),
        "the new thread holds no module"
    );
    assert_eq!(offload.wake_in(at(IMAGE_DEADLINE.get())), None);
    offload
        .load(ConverterFamily::Images, Payload::new(Vec::new()))
        .expect("the new thread takes the module");
    assert!(offload.send(decode_job(2)).is_ok());
    let mut threads = spawned.lock().expect("the test holds the lock");
    assert_eq!(threads.len(), 1, "one thread is spawned");
    threads.iter_mut().for_each(ConverterThread::serve);
    let answers = offload.take_answers(at(IMAGE_DEADLINE.get()));
    assert!(matches!(
        answers.as_slice(),
        [(ticket, _, Ok(Converted::Pixels(_)))] if ticket.get() == 2
    ));
}

/// `ARCH-108`: the deadline runs from the latest answer, so a thread that
/// keeps answering keeps the jobs it holds.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn the_deadline_runs_from_the_latest_answer() {
    let (link, ends) = converter_channels(&Doorbell::new());
    let (mut thread, _) = ConverterThread::new(ends);
    let mut offload = Offload::over(link);
    offload
        .load(ConverterFamily::Images, Payload::new(Vec::new()))
        .expect("the thread takes the module");
    assert!(offload.send(decode_job(1)).is_ok());
    assert!(offload.take_answers(at(0.0)).is_empty());
    thread.serve();
    assert!(offload.send(decode_job(2)).is_ok());
    let late = IMAGE_DEADLINE.get() * 0.9;
    assert_eq!(offload.take_answers(at(late)).len(), 1, "job 1 answers");
    let past_send = IMAGE_DEADLINE.get() * 1.5;
    assert!(
        offload.take_answers(at(past_send)).is_empty(),
        "job 2 waits: its thread answered within the deadline"
    );
    let past_answer = late + IMAGE_DEADLINE.get();
    assert!(matches!(
        offload.take_answers(at(past_answer)).as_slice(),
        [(_, _, Err(ConvertError::Absent))]
    ));
}

/// A PDF write of an empty document, which no test thread serves.
#[cfg(not(target_arch = "wasm32"))]
fn pdf_job(ticket: u64) -> Job {
    Job {
        ticket: Seq::new(ticket),
        owner: JobOwner::Prose(Id::from_bytes([1; 16])),
        work: Work::Convert(Conversion::WritePdf {
            document: Box::new(ambre_draw::list::PrintDocument::default()),
        }),
    }
}

/// A sheet read, which no test thread serves.
#[cfg(not(target_arch = "wasm32"))]
fn sheet_job(ticket: u64) -> Job {
    Job {
        work: Work::Convert(Conversion::ReadXlsx {
            data: Payload::new(Vec::new()),
        }),
        ..pdf_job(ticket)
    }
}

/// `ARCH-127`: the job the thread works on is the oldest in flight, and
/// its family sets the deadline. A sheet read is failed at the Office
/// deadline, never held to the longer deadline of a decode queued behind
/// it. A decode is held to its own deadline, never failed at the shorter
/// one of a sheet read behind it.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn the_oldest_job_in_flight_sets_the_deadline_by_its_family() {
    let office = answer_deadline(ConverterFamily::Office).get();
    assert!(
        office < IMAGE_DEADLINE.get(),
        "the test needs two deadlines"
    );
    let (link, _stuck) = converter_channels(&Doorbell::new());
    let mut offload = Offload::over(link);
    assert!(offload.send(sheet_job(1)).is_ok());
    assert!(offload.send(decode_job(2)).is_ok());
    assert!(offload.take_answers(at(0.0)).is_empty());
    assert!(offload.take_answers(at(office - 1.0)).is_empty());
    assert_eq!(
        offload.take_answers(at(office)).len(),
        2,
        "the sheet read is the oldest: its deadline fails both"
    );
    let (link, _stuck) = converter_channels(&Doorbell::new());
    let mut offload = Offload::over(link);
    assert!(offload.send(decode_job(3)).is_ok());
    assert!(offload.send(sheet_job(4)).is_ok());
    assert!(offload.take_answers(at(0.0)).is_empty());
    assert!(
        offload.take_answers(at(office)).is_empty(),
        "the decode outlasts the deadline of the sheet read behind it"
    );
    assert!(
        offload
            .wake_in(at(office))
            .is_some_and(|left| left > Duration::ZERO),
        "the Logic thread parks until the deadline of the decode"
    );
    assert_eq!(offload.take_answers(at(IMAGE_DEADLINE.get())).len(), 2);
}

/// `ARCH-127`: no family runs under a deadline shorter than the floor.
#[test]
fn no_family_falls_under_the_floor() {
    assert!(
        ConverterFamily::ALL
            .iter()
            .all(|family| answer_deadline(*family) >= FLOOR_DEADLINE)
    );
}

/// `ARCH-127`: a PDF write runs under the deadline of its family.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_pdf_write_runs_under_the_pdf_deadline() {
    let (link, _stuck) = converter_channels(&Doorbell::new());
    let mut offload = Offload::over(link);
    let pdf = answer_deadline(ConverterFamily::Pdf).get();
    assert!(offload.send(pdf_job(1)).is_ok());
    assert!(offload.take_answers(at(0.0)).is_empty());
    assert!(offload.take_answers(at(pdf - 1.0)).is_empty());
    assert!(matches!(
        offload.take_answers(at(pdf)).as_slice(),
        [(_, _, Err(ConvertError::Absent))]
    ));
}

/// `ARCH-128`: a CSV read runs under the deadline of the tables
/// family, the measured figure and not the floor.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_csv_read_runs_under_the_tables_deadline() {
    let tables = answer_deadline(ConverterFamily::Tables);
    assert!(tables > FLOOR_DEADLINE, "the tables deadline is measured");
    let (link, _stuck) = converter_channels(&Doorbell::new());
    let mut offload = Offload::over(link);
    let csv = Job {
        work: Work::Convert(Conversion::ReadCsv {
            data: Payload::new(Vec::new()),
            delimiter: ambre_convert::CsvDelimiter::COMMA,
            room: ambre_convert::CsvRoom {
                first: ambre_convert::FirstRecord::Kept,
                records: ambre_core::index::Len::new(1),
                fields: ambre_core::index::Len::new(1),
            },
        }),
        ..pdf_job(1)
    };
    assert!(offload.send(csv).is_ok());
    assert!(offload.take_answers(at(0.0)).is_empty());
    assert!(offload.take_answers(at(tables.get() - 1.0)).is_empty());
    assert!(matches!(
        offload.take_answers(at(tables.get())).as_slice(),
        [(_, _, Err(ConvertError::Absent))]
    ));
}

/// `ARCH-108`: past the limit of threads spawned again, no
/// thread is spawned, and every job fails at once.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn past_the_respawn_limit_every_job_fails_at_once() {
    let (link, _stuck) = converter_channels(&Doorbell::new());
    let (spawner, spawned) = hand_spawner();
    let mut offload = Offload::over(link).respawning(spawner);
    let mut clock = 0.0;
    for ticket in 1..=4 {
        offload
            .load(ConverterFamily::Images, Payload::new(Vec::new()))
            .expect("the thread takes the module");
        assert!(offload.send(decode_job(ticket)).is_ok());
        assert!(offload.take_answers(at(clock)).is_empty());
        clock += IMAGE_DEADLINE.get();
        assert_eq!(offload.take_answers(at(clock)).len(), 1);
    }
    assert_eq!(
        Count::<Respawns>::of(spawned.lock().expect("lock").len()),
        RESPAWN_LIMIT
    );
    assert_eq!(
        offload.load(ConverterFamily::Images, Payload::new(Vec::new())),
        Err(ConvertError::Absent)
    );
    assert!(matches!(
        offload.send(decode_job(5)),
        Err((_, _, ConvertError::Absent))
    ));
}

/// `ARCH-131`: a thread held lost that comes back runs nothing it was
/// sent. It compiles no module queued to it, drops the jobs that wait,
/// and its loop ends, so its worker returns what the jobs held.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_thread_held_lost_that_comes_back_runs_nothing_and_ends() {
    let (link, ends) = converter_channels(&Doorbell::new());
    let (mut stuck, _) = ConverterThread::new(ends);
    let (spawner, spawned) = hand_spawner();
    let mut offload = Offload::over(link).respawning(spawner);
    offload
        .load(ConverterFamily::Images, Payload::new(Vec::new()))
        .expect("the thread takes the module");
    assert!(offload.send(decode_job(1)).is_ok());
    assert!(offload.send(decode_job(2)).is_ok());
    assert!(offload.take_answers(at(0.0)).is_empty());
    assert_eq!(
        offload.take_answers(at(IMAGE_DEADLINE.get())).len(),
        2,
        "each job in flight fails once"
    );
    assert_eq!(spawned.lock().expect("lock").len(), 1, "the next thread");
    assert!(!stuck.from_logic.is_empty(), "the load and the jobs wait");
    stuck.serve();
    assert!(stuck.modules.is_empty(), "no module is compiled");
    assert!(stuck.from_logic.is_empty(), "what waited is dropped");
    assert!(stuck.is_over(), "its loop ends");
}

/// `ARCH-132`: a session holds at most four threads held lost: the first
/// thread and each thread spawned again. Past them no thread is spawned,
/// so no deadline holds a fifth one lost.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_session_holds_at_most_four_threads_held_lost() {
    let (spawner, spawned) = hand_spawner();
    let mut offload = Offload::started(ConverterThreads::on_demand(spawner));
    let mut lost = 0usize;
    let mut clock = 0.0;
    for ticket in 1..=8 {
        offload.start();
        if offload
            .load(ConverterFamily::Images, Payload::new(Vec::new()))
            .is_err()
        {
            continue;
        }
        assert!(offload.send(decode_job(ticket)).is_ok());
        assert!(offload.take_answers(at(clock)).is_empty());
        clock += IMAGE_DEADLINE.get();
        assert_eq!(offload.take_answers(at(clock)).len(), 1);
        lost += 1;
    }
    assert_eq!(lost, 4, "the first thread and three spawned again");
    assert_eq!(spawned.lock().expect("lock").len(), lost);
    assert_eq!(offload.respawns, RESPAWN_LIMIT);
}

/// `ARCH-107`: an instance that stopped mid-job is loaded again, as one
/// past the memory bound is. An instance that answered keeps its memory.
#[test]
fn an_instance_that_stopped_mid_job_is_loaded_again() {
    let stopped: Result<Converted, ConvertError> =
        Err(ConvertError::Stopped("unreachable".to_owned()));
    assert!(needs_reload(&stopped, None));
    assert!(!needs_reload(&Err(ConvertError::Malformed), None));
    assert!(!needs_reload(
        &Ok(Converted::File(Payload::new(Vec::new()))),
        None
    ));
    assert!(needs_reload(
        &Err(ConvertError::Malformed),
        Some(RESET_FOOTPRINT.plus(Count::new(1)))
    ));
}

#[test]
fn a_footprint_past_the_bound_resets_the_module_and_the_host_never_does() {
    assert!(!needs_reset(None));
    assert!(!needs_reset(Some(RESET_FOOTPRINT)));
    assert!(needs_reset(Some(RESET_FOOTPRINT.plus(Count::new(1)))));
}
