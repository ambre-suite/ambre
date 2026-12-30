// ambre-logic/src/converter_thread.rs
// ============================================================================
// The converter thread, beside the UI and Logic threads of the Main instance
// (`ambre-spec-architecture.md section 2`, the converter thread). It runs
// every conversion, each in the module of its family. It also runs the two
// long parts of the copy of a document, in the code of this instance.
//
// The Logic thread sends a job and never waits for its answer. The answer
// rings the Logic thread's bell, and the next pass hands it to the document
// or the channel that asked (`ARCH-098`, `ARCH-101`). The samples cross as a `Vec` on the
// shared heap: the hop between the two threads copies no byte.
//
// A module that traps in a job answers it as unavailable, and its instance
// loads again (`ARCH-107`). A thread that stops answering is caught by a
// deadline on the Logic thread's side, which fails its jobs and spawns
// another thread (`ARCH-108`).
// ============================================================================

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::Duration;

pub use crate::converter_messages::{CopyAnswer, FromConverter, ToConverter, Work};
use ambre_bus::Request;
use ambre_bus::conduit::{self, ChannelSlots, Doorbell, Receiver, Sender, TrySendError};
use ambre_convert::{Conversion, ConvertError, Converted, Converter};
use ambre_core::NarrowCount;
use ambre_core::id::{Channel, Document, Id};
use ambre_core::{
    Bounded, ConverterFamily, ConverterModule, Count, FracMs, Instant, Octets, PageLoad, Payload,
    Seq, TimeSpan,
};

/// The jobs the Logic thread holds in flight on the converter thread at once.
/// Past it a job waits in the Logic thread's backlog, so no channel fills
/// (`ambre-spec-budgets.md section 6`).
pub(crate) const IN_FLIGHT: Count<JobsInFlight> = Count::new(8);

/// The jobs in flight on the converter thread.
pub(crate) enum JobsInFlight {}

impl NarrowCount for JobsInFlight {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("JobsInFlightCount");
}

/// The slots of each channel: the jobs in flight, and one load per family.
/// The thread answers each job once, so its answers never pass the bound.
const SLOTS: Bounded<ChannelSlots> = Bounded::<ChannelSlots>::of::<16>();

/// The memory a module may span after a job before the thread drops it and
/// loads it again. A WebAssembly memory never shrinks: a decode of a large
/// photograph would otherwise hold its peak for the session (`ARCH-099`,
/// `ambre-spec-budgets.md section 6`).
pub const RESET_FOOTPRINT: Count<Octets> = Count::new(64 * 1024 * 1024);

/// How long the converter thread may work on a job of `family` without
/// answering before the Logic thread holds it lost (`ARCH-108`, `ARCH-127`).
/// A measured figure is three times the dearest module call of the family
/// on the largest input it admits, at the phone rate of
/// `ambre-spec-budgets.md section 8`. No figure falls under
/// `FLOOR_DEADLINE`. The deadline runs from the latest answer, so a queue
/// of slow jobs that each answer never trips it.
#[must_use]
pub const fn answer_deadline(family: ConverterFamily) -> TimeSpan<FracMs> {
    match family {
        ConverterFamily::Images => IMAGES_DEADLINE,
        ConverterFamily::Office => OFFICE_DEADLINE,
        ConverterFamily::Pdf => PDF_DEADLINE,
        ConverterFamily::Tables => TABLES_DEADLINE,
        // The markup family measures far under the floor. The boards family
        // keeps the floor unmeasured, since no bench drives it. A spelling
        // job reads at most 1 s, a suggestion on a French word
        // (`ambre-spec-budgets.md`), far under the floor.
        ConverterFamily::Markup
        | ConverterFamily::Boards
        | ConverterFamily::SpellEn
        | ConverterFamily::SpellFr => FLOOR_DEADLINE,
    }
}

/// The answer deadline of the images family: a JPEG at the source bound.
const IMAGES_DEADLINE: TimeSpan<FracMs> = TimeSpan::new(45_000.0);

/// The answer deadline of the Office family: a sheet written at the part
/// bound.
const OFFICE_DEADLINE: TimeSpan<FracMs> = TimeSpan::new(40_000.0);

/// The answer deadline of the PDF family: a document and the pictures an
/// export admits.
const PDF_DEADLINE: TimeSpan<FracMs> = TimeSpan::new(35_000.0);

/// The answer deadline of the tables family: a CSV file read at the import
/// bound, one short field a line (`ARCH-128`).
const TABLES_DEADLINE: TimeSpan<FracMs> = TimeSpan::new(45_000.0);

/// The shortest answer deadline. A deadline catches a thread that stopped,
/// which is rare, so a shorter one buys little and risks failing a job that
/// still works.
const FLOOR_DEADLINE: TimeSpan<FracMs> = TimeSpan::new(30_000.0);

/// The spawns the Logic thread tries again in one session, past the first
/// (`ambre-spec-budgets.md section 6`). A missed deadline asks one
/// (`ARCH-108`), and so does a job after a spawn that failed (`ARCH-118`). A
/// thread held lost is never terminated, so a session holds at most four of
/// them (`ARCH-132`). `ambre-spec-budgets.md section 6` counts what each keeps.
pub(crate) const RESPAWN_LIMIT: Count<Respawns> = Count::new(3);

/// The converter spawns tried again after a missed deadline or a failed
/// spawn.
pub(crate) enum Respawns {}

impl NarrowCount for Respawns {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("RespawnCount");
}

/// The Logic thread's end of the converter thread.
pub struct ConverterLink {
    to: Sender<ToConverter>,
    from: Receiver<FromConverter>,
}

/// The converter thread's ends, handed to [`run_converter_thread`].
pub struct ConverterThreadEnds {
    bell: Doorbell,
    from_logic: Receiver<ToConverter>,
    to_logic: Sender<FromConverter>,
}

/// How the Logic thread spawns another converter thread once one stops
/// answering (`ARCH-108`). The page builds it over the platform's threads,
/// spawns the first thread with it, and hands it to the Logic thread. It
/// gives back the Logic thread's end of the new thread, or `None` when the
/// platform refused the spawn: the spawner logs the reason.
pub struct ConverterSpawner(Box<dyn Fn() -> Option<ConverterLink> + Send>);

impl ConverterSpawner {
    /// The spawner that runs `spawn`.
    pub fn new(spawn: impl Fn() -> Option<ConverterLink> + Send + 'static) -> Self {
        Self(Box::new(spawn))
    }

    /// Spawn a converter thread, and give back the Logic thread's end of it.
    #[must_use]
    pub fn spawn(&self) -> Option<ConverterLink> {
        (self.0)()
    }

    /// The spawner the page builds over `wasm_thread`: each thread is a
    /// worker of the Main instance, and its answers ring `logic_bell`. A spawn
    /// from the Logic worker posts to the page's thread, which creates the
    /// worker, so the page's thread must run its event loop.
    #[cfg(target_arch = "wasm32")]
    #[must_use]
    pub fn over_threads(logic_bell: Doorbell) -> Self {
        Self::new(move || {
            let (link, ends) = converter_channels(&logic_bell);
            match wasm_thread::Builder::new()
                .name("converter".to_owned())
                .spawn(move || run_converter_thread(ends))
            {
                Ok(_) => Some(link),
                Err(error) => {
                    tracing::error!("the converter thread did not start: {error}");
                    None
                }
            }
        })
    }
}

/// The spawner of the converter threads, handed to the Logic thread at boot.
/// The boot spawns no thread: the first job spawns the first one
/// (`ARCH-112`), so a session that converts nothing never pays a worker.
pub struct ConverterThreads {
    spawner: ConverterSpawner,
}

impl ConverterThreads {
    /// Keep `spawner` for the first thread and the next ones. A spawn that
    /// fails is no fatal error (`ARCH-100`).
    #[must_use]
    pub fn on_demand(spawner: ConverterSpawner) -> Self {
        Self { spawner }
    }
}

/// The two channels between the Logic thread and the converter thread. An
/// answer rings `logic_bell`, so a parked Logic thread wakes for it.
#[must_use]
pub fn converter_channels(logic_bell: &Doorbell) -> (ConverterLink, ConverterThreadEnds) {
    let bell = Doorbell::new();
    let (to, from_logic) = conduit::to_worker(SLOTS, &bell);
    let (to_logic, from) = conduit::to_worker(SLOTS, logic_bell);
    (
        ConverterLink { to, from },
        ConverterThreadEnds {
            bell,
            from_logic,
            to_logic,
        },
    )
}

// -- The thread --------------------------------------------------------------

/// The converter thread's state: one instance per family it was handed.
pub struct ConverterThread {
    from_logic: Receiver<ToConverter>,
    to_logic: Sender<FromConverter>,
    modules: BTreeMap<ConverterFamily, Held>,
}

/// A family's module bytes, kept to load the instance again, and the
/// instance, or why it did not load.
struct Held {
    module: Payload<ConverterModule>,
    converter: Result<Converter, ConvertError>,
}

impl ConverterThread {
    /// The thread's state over `ends`, without its bell: a test serves it by
    /// hand.
    #[must_use]
    pub fn new(ends: ConverterThreadEnds) -> (Self, Doorbell) {
        let ConverterThreadEnds {
            bell,
            from_logic,
            to_logic,
        } = ends;
        (
            Self {
                from_logic,
                to_logic,
                modules: BTreeMap::new(),
            },
            bell,
        )
    }

    /// Serve every message queued now, in order. A load comes before the
    /// jobs that need it, so a job never meets a module still on its way.
    ///
    /// A thread the Logic thread held lost runs nothing more: the Logic
    /// thread dropped its end and failed every job it sent (`ARCH-108`). So
    /// the thread drops what still waits, and its loop ends (`ARCH-131`).
    pub fn serve(&mut self) {
        let queued = self.from_logic.len();
        for _ in 0..queued.get() {
            if self.to_logic.is_disconnected() {
                self.drop_queued();
                return;
            }
            let Ok(message) = self.from_logic.try_recv() else {
                return;
            };
            match message {
                ToConverter::Load { family, module } => {
                    let converter = Converter::load(family, &module);
                    self.modules.insert(family, Held { module, converter });
                }
                ToConverter::Run { ticket, work } => {
                    let answer = match work {
                        Work::Convert(conversion) => FromConverter::Converted {
                            ticket,
                            answer: self.run(&conversion),
                        },
                        Work::Copy(task) => FromConverter::Copied(CopyAnswer {
                            ticket,
                            copied: task.run(),
                            task,
                        }),
                    };
                    // The Logic thread holds at most `IN_FLIGHT` jobs, so the
                    // channel holds every answer. A Logic thread gone takes
                    // its answers with it.
                    if let Err(TrySendError::Full(_)) = self.to_logic.try_send(answer) {
                        tracing::error!(
                            "the converter thread dropped an answer: its channel is full"
                        );
                    }
                }
            }
        }
    }

    /// Run `conversion` on its family's instance, then drop an instance that
    /// trapped or whose memory grew past [`RESET_FOOTPRINT`], and load it
    /// again.
    fn run(&mut self, conversion: &Conversion) -> Result<Converted, ConvertError> {
        let family = conversion.family();
        let held = self.modules.get_mut(&family).ok_or(ConvertError::Absent)?;
        let converter = held.converter.as_ref().map_err(Clone::clone)?;
        let answer = converter.convert(conversion);
        if needs_reload(&answer, converter.footprint()) {
            held.converter = Converter::load(family, &held.module);
        }
        answer
    }

    /// The span of `family`'s instance now. The browser's tests alone.
    #[cfg(all(test, target_arch = "wasm32"))]
    fn footprint(&self, family: ConverterFamily) -> Option<Count<Octets>> {
        self.modules
            .get(&family)
            .and_then(|held| held.converter.as_ref().ok())
            .and_then(Converter::footprint)
    }

    /// Drop each message queued now. A job's file and a module's bytes go
    /// back to the shared heap, and no instance is compiled for them.
    fn drop_queued(&mut self) {
        self.from_logic.try_iter_now().for_each(drop);
        tracing::info!("the converter thread was held lost: it drops what waits");
    }

    /// Whether every sender of the Logic thread is gone and nothing waits.
    fn is_over(&self) -> bool {
        self.from_logic.is_empty() && self.from_logic.is_disconnected()
    }
}

/// Whether an instance whose memory spans `footprint` is dropped and loaded
/// again (`ARCH-099`). The host runs the engine in its own heap, and reports
/// no footprint.
#[must_use]
pub fn needs_reset(footprint: Option<Count<Octets>>) -> bool {
    footprint.is_some_and(|bytes| bytes > RESET_FOOTPRINT)
}

/// Whether the instance that gave `answer`, and whose memory spans
/// `footprint` after it, is dropped and loaded again. A module that stopped
/// mid-job, a trap above all, may have left its memory half written, so the
/// next job never runs on it (`ARCH-107`). A memory past the bound is the
/// other case (`ARCH-099`).
#[must_use]
pub fn needs_reload(
    answer: &Result<Converted, ConvertError>,
    footprint: Option<Count<Octets>>,
) -> bool {
    matches!(answer, Err(ConvertError::Stopped(_))) || needs_reset(footprint)
}

/// The Logic thread's monotonic clock, which the answer deadline reads. In
/// the browser it is the worker's `performance.now()`; a worker without one
/// reads zero for ever, and the deadline never trips.
#[cfg(target_arch = "wasm32")]
pub(crate) fn now() -> Instant<PageLoad> {
    crate::pass_clock().unwrap_or_default()
}

/// The Logic thread's monotonic clock, which the answer deadline reads: on
/// the host, the time since the first read.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn now() -> Instant<PageLoad> {
    static ORIGIN: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    let origin = *ORIGIN.get_or_init(std::time::Instant::now);
    Instant::after_epoch(TimeSpan::from_duration(origin.elapsed()))
}

/// Run the converter thread to completion: serve each job in order, then park
/// on its bell. It exits once the Logic thread dropped its end.
///
/// A thread that cannot bind its bell answers nothing. The Logic thread then
/// sees its jobs unanswered, and its link reports the thread gone once the
/// ends drop here (`ARCH-100`).
pub fn run_converter_thread(ends: ConverterThreadEnds) {
    let (mut thread, bell) = ConverterThread::new(ends);
    let Some(waiter) = bell.bind() else {
        tracing::error!("the converter thread's bell is bound to another thread");
        return;
    };
    tracing::info!("Ambre converter thread starting");
    loop {
        thread.serve();
        if thread.is_over() {
            tracing::info!("Ambre converter thread exiting");
            return;
        }
        if thread.from_logic.is_empty() {
            waiter.wait();
        }
    }
}

// -- The Logic thread's side -----------------------------------------------------

/// Who asked for a job, so its answer reaches it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum JobOwner {
    /// A picture of a Prose document, by the ticket Prose minted.
    Prose(Id<Document>),
    /// The read of an import or the write of an export of a Prose document,
    /// by the ticket Prose minted (`ARCH-122`).
    ProseFile(Id<Document>),
    /// A picture over the cells of a workbook, by the ticket Trame minted.
    Trame(Id<Document>),
    /// The read of an import or the write of an export of a Trame workbook,
    /// by the ticket Trame minted (`ARCH-123`).
    TrameFile(Id<Document>),
    /// A picture a Toile board inserts, by the ticket Toile minted.
    Toile(Id<Document>),
    /// The PNG export of a Toile board, answered as its file
    /// (`toile-import-export`).
    ToilePng(Id<Document>),
    /// A picture of one slide of a Toile board (`toile-presentation`).
    ToileSlide {
        document_id: Id<Document>,
        frame: Id<ambre_core::id::Frame>,
        size: ambre_toile::message::SlidePictureSize,
        theme: ambre_toile::message::PageTheme,
    },
    /// The write of a Toile deck's PDF export, by the ticket this thread
    /// minted, and the report the file answers with (`ARCH-124`).
    DeckPdf {
        document_id: Id<Document>,
        report: Box<ambre_toile::message::ToileReport>,
    },
    /// The read of an import or the write of an export of a Toile board, by
    /// the ticket Toile minted (`ARCH-129`).
    ToileFile(Id<Document>),
    /// The preview of a Murmure message.
    Murmure {
        channel_id: Id<Channel>,
        media_ref: ambre_core::Validated<ambre_bus::ContentHash>,
    },
    /// The face of a user's avatar, for the canvas of the page
    /// (`PROFILE-003`).
    Face {
        user_id: Id<ambre_core::id::User>,
        avatar: Id<ambre_core::id::Avatar>,
    },
    /// The copy that awaits the ticket (`DUP-012`).
    Copy,
}

/// A job in flight on the converter thread: its ticket, who asked, and the
/// family whose deadline it runs under. A copy has none.
struct Flight {
    ticket: Seq<Request>,
    owner: JobOwner,
    family: Option<ConverterFamily>,
}

/// Which answer deadline the jobs in flight run under.
#[derive(Clone, Copy, Debug)]
enum Deadline {
    /// The deadline of the family of the oldest job in flight
    /// ([`answer_deadline`]).
    PerFamily,
    /// One deadline for every family: a host test's.
    #[cfg(all(test, any(not(target_arch = "wasm32"), target_feature = "atomics")))]
    Fixed(TimeSpan<FracMs>),
}

impl Deadline {
    /// The deadline a job of `family` runs under. A copy runs under the
    /// shortest one (`ambre-spec-budgets.md section 8`).
    fn of(self, family: Option<ConverterFamily>) -> TimeSpan<FracMs> {
        match self {
            Self::PerFamily => family.map_or(FLOOR_DEADLINE, answer_deadline),
            #[cfg(all(test, any(not(target_arch = "wasm32"), target_feature = "atomics")))]
            Self::Fixed(span) => span,
        }
    }
}

/// A job the Logic thread holds back: its module is not here yet, or the
/// thread holds [`IN_FLIGHT`] jobs already.
pub(crate) struct Job {
    pub(crate) ticket: Seq<Request>,
    pub(crate) owner: JobOwner,
    pub(crate) work: Work,
}

pub(crate) use ambre_convert::JobFailure;

/// The failure an error of the converter means to its owner. The words of
/// the error reach the log here, and nowhere else.
pub(crate) fn failure_of(error: &ConvertError) -> JobFailure {
    match error {
        ConvertError::Refused(words) => {
            tracing::debug!("the converter refused a job: {words}");
            JobFailure::Refused
        }
        other => {
            tracing::debug!("a job of the converter thread failed: {other}");
            JobFailure::Unavailable
        }
    }
}

/// Whether the first converter thread is still owed to the first job
/// (`ARCH-112`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum FirstSpawn {
    /// No job asked for a thread yet.
    Owed,
    /// The spawner was asked once, whatever it gave back.
    Asked,
}

/// The Logic thread's view of the converter thread. It holds the link, the
/// jobs in flight in the order they left, the backlog and the families the
/// thread holds. It also holds the answer deadline: the instant of the latest
/// progress, and the spawner of the first thread and of the next
/// (`ARCH-108`, `ARCH-112`).
pub(crate) struct Offload {
    link: Option<ConverterLink>,
    first: FirstSpawn,
    /// The thread serves its jobs in the order they left, so the first one is
    /// the job it works on (`ARCH-127`).
    in_flight: VecDeque<Flight>,
    backlog: VecDeque<Job>,
    /// The answers of copies, until the pass takes them.
    copied: Vec<CopyAnswer>,
    loaded: BTreeSet<ConverterFamily>,
    /// The latest answer, or the first pass that saw a job in flight on an
    /// idle thread. `None` while nothing is in flight.
    progress: Option<Instant<PageLoad>>,
    deadline: Deadline,
    spawner: Option<ConverterSpawner>,
    respawns: Count<Respawns>,
}

impl Default for Offload {
    fn default() -> Self {
        Self {
            link: None,
            first: FirstSpawn::Asked,
            in_flight: VecDeque::new(),
            backlog: VecDeque::new(),
            copied: Vec::new(),
            loaded: BTreeSet::new(),
            progress: None,
            deadline: Deadline::PerFamily,
            spawner: None,
            respawns: Count::new(0),
        }
    }
}

impl Offload {
    /// The view over `link`, which spawns no other thread.
    #[cfg(test)]
    pub(crate) fn over(link: ConverterLink) -> Self {
        Self {
            link: Some(link),
            ..Self::default()
        }
    }

    /// The view that spawns its first thread on the first job, with the
    /// spawner of `threads` (`ARCH-112`). Once a thread misses the deadline,
    /// the same spawner spawns the next.
    pub(crate) fn started(threads: ConverterThreads) -> Self {
        Self {
            first: FirstSpawn::Owed,
            spawner: Some(threads.spawner),
            ..Self::default()
        }
    }

    /// Spawn a converter thread when a job needs one and none runs. The
    /// first spawn counts against no respawn limit (`ARCH-112`). A spawn that
    /// failed, the first or a respawn, is tried again by the next job, and
    /// each try counts against [`RESPAWN_LIMIT`] (`ARCH-118`). A job with no
    /// thread fails as a module that did not load (`ARCH-100`).
    pub(crate) fn start(&mut self) {
        if self.link.is_some() {
            return;
        }
        let Some(spawner) = self.spawner.as_ref() else {
            return;
        };
        match self.first {
            FirstSpawn::Owed => self.first = FirstSpawn::Asked,
            FirstSpawn::Asked if self.respawns < RESPAWN_LIMIT => {
                tracing::warn!("the converter thread is spawned again: the last spawn failed");
                self.respawns = self.respawns.plus(Count::new(1));
            }
            FirstSpawn::Asked => return,
        }
        self.link = spawner.spawn();
    }

    /// The same view, which spawns the next thread with `spawner`.
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn respawning(self, spawner: ConverterSpawner) -> Self {
        Self {
            spawner: Some(spawner),
            ..self
        }
    }

    /// The same view, under one answer deadline for every family. The
    /// browser's tests reach it on the threaded build alone.
    #[cfg(all(test, any(not(target_arch = "wasm32"), target_feature = "atomics")))]
    pub(crate) fn with_deadline(self, deadline: TimeSpan<FracMs>) -> Self {
        Self {
            deadline: Deadline::Fixed(deadline),
            ..self
        }
    }

    /// Whether the thread was handed `family`'s module.
    pub(crate) fn holds(&self, family: ConverterFamily) -> bool {
        self.loaded.contains(&family)
    }

    /// Hand the thread `family`'s module.
    ///
    /// # Errors
    ///
    /// The reason the thread cannot take it: it is gone, or there is none.
    pub(crate) fn load(
        &mut self,
        family: ConverterFamily,
        module: Payload<ConverterModule>,
    ) -> Result<(), ConvertError> {
        let link = self.link.as_ref().ok_or_else(gone)?;
        match link.to.try_send(ToConverter::Load { family, module }) {
            Ok(()) => {
                self.loaded.insert(family);
                Ok(())
            }
            Err(_) => Err(gone()),
        }
    }

    /// Send `job` now, or keep it in the backlog while [`IN_FLIGHT`] jobs
    /// run.
    ///
    /// # Errors
    ///
    /// The job's ticket and owner, with the reason, when the thread is gone.
    pub(crate) fn send(&mut self, job: Job) -> Result<(), (Seq<Request>, JobOwner, ConvertError)> {
        if Count::<JobsInFlight>::of(self.in_flight.len()) >= IN_FLIGHT {
            self.backlog.push_back(job);
            return Ok(());
        }
        let Job {
            ticket,
            owner,
            work,
        } = job;
        let Some(link) = self.link.as_ref() else {
            return Err((ticket, owner, gone()));
        };
        let family = work.family();
        match link.to.try_send(ToConverter::Run { ticket, work }) {
            Ok(()) => {
                self.in_flight.push_back(Flight {
                    ticket,
                    owner,
                    family,
                });
                Ok(())
            }
            Err(_) => Err((ticket, owner, gone())),
        }
    }

    /// Whether no job is in flight and none waits in the backlog.
    #[cfg(test)]
    pub(crate) fn is_idle(&self) -> bool {
        self.in_flight.is_empty() && self.backlog.is_empty()
    }

    /// Whether an answer waits.
    pub(crate) fn has_answers(&self) -> bool {
        self.link.as_ref().is_some_and(|link| !link.from.is_empty())
    }

    /// Whether the thread is gone while jobs wait on it.
    fn is_lost(&self) -> bool {
        self.link
            .as_ref()
            .is_none_or(|link| link.to.is_disconnected())
    }

    /// The answers queued now, each with the owner that asked, read at
    /// `now`. Every job in flight fails when the thread is gone. It fails
    /// too when the thread answered nothing for the deadline: that thread is
    /// held lost, and the next one is spawned (`ARCH-108`). The backlog moves
    /// up into the room the answers freed.
    pub(crate) fn take_answers(
        &mut self,
        now: Instant<PageLoad>,
    ) -> Vec<(Seq<Request>, JobOwner, Result<Converted, ConvertError>)> {
        let mut out = Vec::new();
        let held = self.in_flight.len();
        if let Some(link) = self.link.as_ref() {
            for message in link.from.try_iter_now() {
                let ticket = message.ticket();
                let flight = self.in_flight.iter().position(|f| f.ticket == ticket);
                let Some(Flight { owner, .. }) = flight.and_then(|at| self.in_flight.remove(at))
                else {
                    continue;
                };
                match message {
                    FromConverter::Converted { answer, .. } => out.push((ticket, owner, answer)),
                    FromConverter::Copied(answer) => self.copied.push(answer),
                }
            }
        }
        let answered = self.in_flight.len() < held;
        if self.is_lost() && !self.in_flight.is_empty() {
            out.extend(
                self.in_flight
                    .drain(..)
                    .map(|Flight { ticket, owner, .. }| (ticket, owner, Err(gone()))),
            );
        }
        if self.in_flight.is_empty() {
            self.progress = None;
        } else if answered || self.progress.is_none() {
            self.progress = Some(now);
        } else if self.is_due(now) {
            tracing::warn!("the converter thread answered nothing before its deadline");
            out.extend(
                self.in_flight
                    .drain(..)
                    .map(|Flight { ticket, owner, .. }| (ticket, owner, Err(ConvertError::Absent))),
            );
            self.respawn();
        }
        out
    }

    /// The answers of copies the last [`take_answers`](Self::take_answers)
    /// read.
    pub(crate) fn take_copied(&mut self) -> Vec<CopyAnswer> {
        std::mem::take(&mut self.copied)
    }

    /// Whether a pass is due for the jobs in flight, read at `now`. Either
    /// the thread answered none of them for the deadline, or no pass dated
    /// them yet.
    pub(crate) fn is_due(&self, now: Instant<PageLoad>) -> bool {
        self.current_deadline()
            .is_some_and(|deadline| self.progress.is_none_or(|since| now - since >= deadline))
    }

    /// The deadline of the job the thread works on: the oldest in flight,
    /// under the deadline of its family (`ARCH-127`). `None` while nothing
    /// is in flight.
    fn current_deadline(&self) -> Option<TimeSpan<FracMs>> {
        self.in_flight
            .front()
            .map(|flight| self.deadline.of(flight.family))
    }

    /// How long the Logic thread may park before the deadline trips, read at
    /// `now`. `None` while nothing is in flight: it may park for good.
    pub(crate) fn wake_in(&self, now: Instant<PageLoad>) -> Option<Duration> {
        let deadline = self.current_deadline()?;
        let left = self
            .progress
            .map_or(TimeSpan::ZERO, |since| deadline - (now - since));
        // A span past the deadline, negative or not a number, wakes at once.
        Some(Duration::try_from_secs_f64(left.get() / 1000.0).unwrap_or(Duration::ZERO))
    }

    /// Hold the thread lost: drop its link, so a thread that comes back finds
    /// its queues closed and ends, and spawn the next one. The new thread
    /// holds no module, so the next job of each family loads it again. Past
    /// [`RESPAWN_LIMIT`] no thread is spawned, and every job fails at once
    /// (`ARCH-100`).
    fn respawn(&mut self) {
        self.link = None;
        self.loaded.clear();
        self.progress = None;
        if self.respawns >= RESPAWN_LIMIT {
            tracing::warn!("the converter thread is not spawned again: its limit is reached");
            return;
        }
        if let Some(spawner) = self.spawner.as_ref() {
            self.respawns = self.respawns.plus(Count::new(1));
            self.link = spawner.spawn();
        }
    }

    /// The jobs of the backlog that fit in flight now, oldest first.
    pub(crate) fn release(&mut self) -> Vec<Job> {
        let room = IN_FLIGHT
            .get()
            .saturating_sub(Count::<JobsInFlight>::of(self.in_flight.len()).get());
        let take = usize::try_from(room).unwrap_or(0).min(self.backlog.len());
        self.backlog.drain(..take).collect()
    }
}

/// The failure of a job whose thread is gone or was never spawned. Its
/// module is absent, as a module that did not load is (`ARCH-100`).
fn gone() -> ConvertError {
    tracing::debug!("the converter thread is not running");
    ConvertError::Absent
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "converter_thread_tests.rs"]
mod tests;

/// The reset of an instance in the browser, on a module written by hand
#[cfg(all(test, target_arch = "wasm32"))]
#[path = "converter_thread_wasm_tests.rs"]
pub(crate) mod wasm_tests;

/// The respawn of a converter thread in the browser, through the spawner the
#[cfg(all(test, target_arch = "wasm32", target_feature = "atomics"))]
#[path = "converter_thread_respawn_tests.rs"]
mod respawn_tests;
