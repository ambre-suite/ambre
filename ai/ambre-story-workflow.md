# AMBRE -- BUILDING A STORY

> The order of the moves between `specs/ambre-roadmap.md` and the specs it points into. Read it
> before the first line. Nothing here is normative: every fact lives in the file it names.

## Core

Read this section at session start. Each line points to the section below that details it.

* Before launching sessions, list the active ones and tell the other coordinators which stories you take ([Running stories in parallel](#running-stories-in-parallel)).
* Run at most six child sessions, assign their schema steps at launch, and land them on `main` in batches ([Coordinating child sessions](#coordinating-child-sessions)).
* Start a story with `just story "<NAME>"`, then `just spec-context-story "<NAME>"`, and read what they print alone ([Before the first line](#before-the-first-line)).
* On an empty output, write the rows first, `unimplemented`, bound to the story ([A story that lands no row](#a-story-that-lands-no-row)).
* Take each new id from `just next-id PREFIX [COUNT]`, never from a grep ([A story that lands no row](#a-story-that-lands-no-row)).
* Make code answer a row, never a `Touches` cell ([A story that lands no row](#a-story-that-lands-no-row)).
* Write the question and the time box of a spike before its first line ([A spike before the rows](#a-spike-before-the-rows)).
* Never spike in place of a row on security or convergence ([A spike before the rows](#a-spike-before-the-rows)).
* Never merge spike code: its output lands in the corpus ([A spike before the rows](#a-spike-before-the-rows)).
* Fix the spec first when a row cannot be built as written ([Building, and finishing](#building-and-finishing)).
* Ship a row with its mechanism, as the Core of `ai/ambre-testing.md` states ([Building, and finishing](#building-and-finishing)).
* Regenerate `just contracts-write` and `just inventory-write`, then `just ways-in-write` when a command moved, and never recount by hand ([Building, and finishing](#building-and-finishing)).
* Name each allowlist line the story adds, with its reason, in the report ([Building, and finishing](#building-and-finishing)).
* Compare each touched state with its mockup, light and dark, before you report done ([Building, and finishing](#building-and-finishing)).
* Tick the box of the story in `specs/ambre-roadmap.md`, then cut its row into the journal ([Building, and finishing](#building-and-finishing)).

## Before the first line

* **Start at the name.** `just story "<NAME>"` prints the roadmap row and how a story is ticked.
  Read it instead of the head of `specs/ambre-roadmap.md`.
* **Then compile the closure.** `just spec-context-story "<NAME>"` prints the closure of every row
  the story lands.
* **Read what it prints, and nothing else.** A document the closure leaves out is a document no row
  of this story cites.
* **Read the documents whole when the closure costs more.** The measure on standard error names
  them.

## A story that lands no row

* **The empty output is an answer.** The corpus carries no rule for that work yet.
* **Write the rows first**, `unimplemented`, under `specs/ambre-spec-template.md` section 1, each
  landing with that story.
* **Take each new id from `just next-id PREFIX`.** It reads `main` and the sibling branches. It
  reserves nothing, so `contracts.py` still catches a clash at merge.
* **Code answers a row, never a `Touches` cell.**
* **A row you cannot write without a measure or a trial** waits for a spike, as the next section
  states.

## A spike before the rows

* **A spike is throwaway code that answers one question.** Paper cannot answer that question.
* **Two kinds of question earn a spike:** how a feature behaves under the hand, and whether a
  design holds a budget.
* **A spike never replaces a row on security or convergence.** Zero-knowledge, sealing, key
  rotation and CRDT convergence take rows first.
* **Write the question and the time box before the first line.** A spike without both is a story
  built without rows.
* **The spike code lives on a branch that never merges.** Nothing is copied out of it. The story
  starts again from the default branch.
* **A logic spike drives a state machine through the hard cases.** A scratch binary or an
  exploratory proptest is enough.
* **The spike stops when the question has an answer**, even when the code almost works. At the end
  of the time box, the spike stops and the question goes back to the user.
* **The output lands in the corpus, never in the code:**
  1. the rows, `unimplemented`, bound to the story;
  2. each measure, against its row of `specs/1-Foundations/ambre-spec-budgets.md`, with its date,
     its device and its command;
  3. each option the spike refused, in the `REJECTED ALTERNATIVES` section of the spec.

## Building, and finishing

* **A row you cannot build as written is a defect of the row.** Fix the spec first. A rule found on
  the way is one more row, written the same way.
* **A row that ships moves three cells.** `Mechanism` names the mechanism, `Gap` reads `none`,
  and `Status` becomes `verified`. The ladder of mechanisms is `ai/ambre-testing.md`.
* **A row whose mechanism does not exist does not ship.** Code ships with its mechanism; a gap
  found after it shipped turns the row `failing`, bound to a Story.
* **A row whose mechanism holds part of the rule is split in two.** The half held is a new row,
  `verified`. The half left keeps its Story, or its obstacle, under its own status.
* **Regenerate the two committed artefacts:** `just contracts-write`, `just inventory-write`.
  Each one re-reads the corpus, so the order is free. The index and the graph are never
  committed: `just index` holds their edges. The counts of each
  `Verification` answer and the `human-review` table of `CONTRIBUTING.md` are among them:
  never recount them by hand.
* **Regenerate the ways in when a command moved.** Run `just ways-in-write` after a command, its
  keys or a place that shows it changed. `just commands` refuses a stale page in CI.
* **The report lists each allowlist line the story adds.** A story that adds a line to
  `ambre-primitives.tsv`, `ambre-newtypes.tsv` or `ambre-unwrap.tsv` names each line with its
  reason when it reports done. For a line of `ambre-primitives.tsv`, the report states which of
  questions 1 to 4 of `ai/ambre-rust-style.md` fails, and why. "The type does not exist yet" is
  no reason: the change adds the type, as `ai/ambre-rust-style.md` states.
* **A story that changes an interface drawn in `research/mockups` compares before it reports
  done.** It screenshots the app in each state it touches, light and dark. It puts each shot
  beside the render of the same state of the mockup, and fixes each difference or names it in its
  report.
  Tests and `verified` rows say that the interface works, never that it looks like its mockup.
* **Tick the box, then cut the row into `specs/ambre-roadmap-journal.md`, verbatim**, as
  `specs/ambre-roadmap.md` section 1 states. Add no account of what was done.

## Running stories in parallel

* **A coordinator announces before it launches.** Before it starts a session on a story, it lists
  the sessions still active and tells each other coordinator which stories it takes. A story
  another coordinator announced is not taken.
* **Nothing is committed on `main` to reserve a story.** The announcement is the reservation; a
  roadmap row stays as it is until its story ships.
* **The second batch to land on `main` renumbers.** When two batches took the same new id, the
  first to land keeps it, and the second takes fresh ids from `just next-id PREFIX` before it
  lands.

## Coordinating child sessions

A coordinator launches child sessions, each building one story on its own branch. It merges them
into its integration branch and lands that branch on `main`.

* **Run at most six child sessions at once.** Twelve spent the usage window in two hours, and their
  merges queued faster than one coordinator could land them.
* **Give one hot area to one child session at a time.** Two sessions on the Prose page paint, or on
  one context panel, conflict at every merge.
* **Cut a large story into slices that land alone.** A child branch merges into the integration
  branch at least every two hours; a branch that waits longer gathers conflicts and renumberings.
* **Assign each schema step at launch.** The coordinator tells each child which version it bumps
  to, since three children bumping the same version renumber twice.
* **Let a child take provisional ids.** It takes `just next-id`, pushes with the numbering gap the
  contracts gate reports, and the coordinator renumbers at the merge.
* **A child runs the tests of the crates it touched and the spec gates.** An agent branch runs no
  CI; `main` runs it once the branch lands.
* **A child pushes each green step and reports in one shape.** The report gives the tip, the ids
  taken, the schema step, the wasm size when a wasm crate changed, and the open questions.
* **An interface story draws the mockup first.** The owner reviews it before any interface code.
* **Merge each child branch with the fast gates.** `cargo fmt --check`, the spec gates,
  `just contracts`, `just primitives` and `cargo check` of the touched crates, native and wasm,
  then push.
* **Run the full belt once per batch.** Before landing, run the tests of every touched crate,
  `just lint`, `just lint-wasm` and `just size`, and fix what fails.
* **Land a batch every two to three hours, or every six child branches,** with
  `git merge --no-ff`.
* **Compare the jobs of `main` against the last run after each landing.** Name the child branch
  behind each new failure, and fix it in the next batch.
* **Raise a size ceiling only on the owner's word.** The commit writes the reason and the
  measures in `specs/1-Foundations/ambre-spec-budgets.md`.
* **Archive a child session as soon as it reports done.**
