# AMBRE -- TESTABILITY

> Ambre is testable by design. Every new line must be reachable by an automated check, the UI
> included. The doctrine, the verification regimes and the mechanism ladder are normative in
> `specs/1-Foundations/ambre-spec-testing.md`. This file routes you to a mechanism.

## Core

Read this section at session start. Each line points to the section below that details it.

* Write the contract row before the code, as `unimplemented` ([Contract rows](#contract-rows)).
* Ship code with a mechanism that runs in CI, or not at all ([Contract rows](#contract-rows)).
* Turn a row `failing` when a gap shows after the code shipped ([Contract rows](#contract-rows)).
* Pick the mechanism by the shape of the code you wrote ([What you just wrote, and what proves it](#what-you-just-wrote-and-what-proves-it)).
* Name a test after the behaviour it proves, and cite its full path ([Rules](#rules)).
* Prove an action of a user from its real key, press or menu entry ([Rules](#rules)).
* Freeze a bug into a named regression test, never into a property ([Rules](#rules)).
* Fix a bug in three steps: a test that reproduces it and fails, the fix, the same test passing ([Rules](#rules)).
* Put a test in a sibling file, as the module layout in the Core of `ai/ambre-rust-style.md` states.
* Run the tier that matches the code: `just test-native`, `just test-db`, `just test-wasm`, `just test-browser` ([Rules](#rules)).
* Gate a database test by the Cargo feature `db`, never by a bare `#[ignore]` ([Rules](#rules)).
* Run Postgres, Redis and Garage under Docker, never on the host ([Rules](#rules)).
* Never stub a backing service to get green ([Rules](#rules)).
* Never mock the database in a server test ([What you just wrote, and what proves it](#what-you-just-wrote-and-what-proves-it)).
* Never skip the db tier for "no Docker": run `just docker-up` ([The db tier in a cloud session](#the-db-tier-in-a-cloud-session)).
* Cite no timed bench as a `Mechanism`; an instruction count of the CI may be one ([Rules](#rules)).
* Set up a fresh cloud session with `bash scripts/cloud_session_setup.sh` ([A fresh cloud session](#a-fresh-cloud-session)).
* Run `just test-wasm` with no variable set by hand ([The wasm tier in a cloud session](#the-wasm-tier-in-a-cloud-session)).

## Contract rows

A contract row is written before the code, as `unimplemented`. Its `Mechanism` cell reads
`not built`, and its `Gap` cell lands with the roadmap Story that will build it. The day that code
ships, the row names a `Mechanism` that runs in CI: code ships with its mechanism, or not at all.

A gap found after the code shipped turns the row `failing`, bound to a Story. A row reads
`verified`, `failing`, `unimplemented` or `human-review`, and `just contracts` refuses any other.
A mechanism that no CI job reaches verifies nothing. Status values and the full grammar are
normative in `specs/ambre-spec-template.md`, section 1.

## What you just wrote, and what proves it

| Code | Mechanism | With |
| :--- | :--- | :--- |
| A pure function: formula parser, VM, DAG | Properties, on host | `proptest`. A property needs an oracle: two independent paths that must agree. |
| CRDT state (`trame`, `toile`, `prose`) | Reference model | 2-peer convergence through `MockSyncHandle` and `apply_remote`; an incremental cache against a full rebuild. |
| Command and event routing (`ambre-logic`, `ambre-sync`) | Host unit test | Test `ambre_bus::conduit` channels on the Logic side; `LogicSink::channel` on the sync side. |
| Anything at the ZK boundary | Typing first, negative test second | Make plaintext unrepresentable (`Payload<Ciphertext>`, `Confidential<Plaintext>`). What the type cannot hold becomes a test asserting an absence. |
| `ambre-crypto` | Strict | Round-trip, tampering, zeroize, `proptest`. |
| `ambre-server` | Model-based over the real services | `#[sqlx::test]`. Never mock the database: for a service that is persistence, mocking tests the mock. |
| A form: `State`, `Msg`, `update` | Host unit test per rule, then properties over random messages | `proptest`, with what must always hold as the oracle. The browser proves the wiring alone (`ai/ambre-rust-style.md`, Forms). |
| Draw calls | Recording mock | `RecordingSurface`, on host. |
| A parser on hostile input: `.ambre`, PDF, xlsx, docx, frame decoder | Fuzzing | A target of `fuzz/`: `just fuzz` runs each one, and the CI `fuzz` job gives each one minute. A crash worth keeping becomes a unit test beside its reader. |
| GPU pipeline | Assisted review and visual check | `./run_server.sh`, plus `trunk serve`: launch the app and look at it. The row's status is then `human-review`, and its `Gap` names the obstacle (`ambre-spec-testing.md` section 3) whose row says who checks it and when. Extract the decision logic out of `cfg(target_arch = "wasm32")` into pure functions first, and unit-test those on host. |
| DOM glue | Extraction, then the browser | Extract the decision logic to host first. What stays DOM is a wasm-tier test or a driven browser, never `human-review`: the `dom-glue` obstacle is lifted. |

## Rules

* **A user action is proved from its entry.** A test that builds the command by hand proves the engine
  alone. The row stays `unimplemented` while no key, press or menu entry sends it. Start the test
  from the real event, on the native rig where it reaches, and in the browser where it does not. When
  an action has an opposite, prove the way back too, once the selection is lost.
* **Name the test after the behaviour it proves**, as the corpus does:
  `convergence_tests::locked_element_ignores_move`. The `Mechanism` cell then cites the full
  path `crate::module::test_name`, checked against the runner output, never guessed. A cell may
  also name a type-level construction or a lint instead of a test, or state that no mechanism
  exists. See the template, section 1.
* **A bug found freezes into a named regression test**, never into a property.
* **Bug-fix workflow.** Every bug fix takes three steps, in this order:
  1. Write the test that reproduces the bug, and run it. It must fail, and for the reason of the
     bug: an assertion that names the wrong behaviour, not a compile error or a setup panic.
  2. Fix the bug.
  3. Run the same test again. It must pass.

  A fix written before its test still goes through step 1. Take the fix out and watch the test
  fail, then put the fix back and watch it pass. A bug no test can reach says so in the commit message, with
  the reason.
* **Four tiers:** `just test-native` on host, `just test-db` for the server, `just test-wasm` for
  every `cfg(target_arch = "wasm32")` surface, `just test-browser` for the whole application.
* **DB and Redis tests are gated by the Cargo feature `db`, never by a bare `#[ignore]`.** Pattern:
  `#[sqlx::test]` plus
  `#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]`.
  `just test-db` runs them, services already up through `docker compose`. `#[sqlx::test]`
  provisions an ephemeral database per test and applies every migration.
* **Postgres, Redis and Garage run under Docker, never on the host**
  (`ambre-spec-testing.md` section 4). The images are the ones `docker-compose.yml` pins, by
  digest. A host `redis-server` or `postgres` is never a substitute, whatever its version. Never
  install a backing service through `apt`, `conda` or a tarball. Never stub one to get green: a
  tier that cannot reach its services reports what it could not run.
* **The db tier runs in a cloud session.** Docker is installed there, so "no Docker" is never the
  reason a tier was skipped. Follow the procedure below.
* **Benchmarks defend the 60 FPS and document open budgets.** Each crate keeps its own
  under `benches/`, and `just fixtures-bench` runs those of `ambre-logic`. No CI job times a bench:
  the CI `instructions` job holds instruction counts, through `just instructions`. A
  contract row may cite such a count as its `Mechanism`, and never a timed bench.

## A fresh cloud session

`bash scripts/cloud_session_setup.sh` installs `just`, the pinned `trunk` and `brotli`, then runs
`just docker-up`. It skips what is present, so an environment's setup script may run it.

## The db tier in a cloud session

Docker is installed, but its daemon is not started, and Docker Hub refuses anonymous pulls from the
session (`429 Too Many Requests`). `just docker-up` handles both: it routes `docker.io` through
Google's mirror, starts the daemon, waits for it, then starts the services. It stops on a host
`postgres` or `redis-server` that holds a port of the stack.

```bash
./run_tests.sh db     # docker-up, the tier, then the services torn down
```

To run the tier by hand, `just docker-up`, then `unset AWS_ACCESS_KEY_ID AWS_SECRET_ACCESS_KEY` (the
proxy exports placeholder keys, and Garage refuses them), then `just test-db`.

**Running the application takes the same path.** A screenshot or a manual check needs the relay,
and `./run_server.sh` runs `just docker-up` first. When `just docker-up` fails, report its message.
Never start a host `redis-server` or `postgres`, never install one, and never skip the check
without saying so.

The daemon does not survive a restart of the container: `just docker-up` again starts it.

## The wasm tier in a cloud session

Run `just test-wasm`, with no variable set by hand. The recipe drives Chrome even where the
environment exports `GECKODRIVER`, and names the Chrome of `BELT_CHROME` to its `chromedriver`.
`scripts/wasm_driver.py` holds the decision and the reason for each step.
