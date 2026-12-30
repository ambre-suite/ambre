# Ambre -- local / CI parity recipes.
#
# Every recipe here is the *exact* invocation CI runs (see
# `.github/workflows/ci.yml`), so `just <recipe>` locally reproduces a CI job
# bit-for-bit. This is the single source of truth for test/lint commands;
# the workflow calls these recipes rather than duplicating the command lines.
#
# Tiers (architecture spec section 4 "Test tiering"):
#   native -- pure Rust on the native x86_64 target, zero external dependency
#             (default tier; the spec calls this the "host" tier).
#   db     -- server integration behind the `db` Cargo feature (postgres/redis/garage).
#   wasm   -- `cfg(target_arch = "wasm32")` surfaces via headless Chrome.

# List recipes.
default:
    @just --list

# Host target only. The wasm `-A warnings` rustflag is scoped to
# `[target.wasm32-unknown-unknown]` in `.cargo/config.toml`, so host clippy
# keeps every warning and `-D warnings` makes them fatal.
#
# Every non-default feature is on, so the code behind one is linted too: the
# fixture machinery, the PDF export and the relay's database half. A panic lint
# that never sees a file holds nothing there (`ARCH-028`). `just primitives`
# refuses a feature a manifest declares that no lint line turns on, unless
# `specs/1-Foundations/ambre-features.tsv` excludes it with its reason
# (`ARCH-033`).

# Lint (native): fmt + clippy with warnings denied.
lint:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --features ambre-logic/fixtures,ambre-toile/pdf,ambre-logic/toile-pdf,ambre-pptx/codec,ambre-server/db,ambre-server/test-helpers,ambre-canvas/tokens,ambre-canvas/shaders,ambre-sync/fuzz,ambre-prose/fuzz,ambre-belt/browser -- -D warnings
    cargo clippy -p ambre-belt --all-targets --features ambre-belt/firefox -- -D warnings
    # The development sign-in, on its own line: the line above reads the
    # refusal a build without it compiles instead (`ZK-045`).
    cargo clippy -p ambre-sync --all-targets --features ambre-sync/dev-login -- -D warnings

# Lint (wasm): the code only the browser compiles -- the application chrome, the
# canvas host, the workers -- which host clippy never reads. `RUSTFLAGS` drops
# the threading flags of `.cargo/config.toml`, as `test-wasm` does, and with
# them the `-A warnings` there. `-D warnings` makes every warning fatal, so a
# warning on wasm-only code fails here as one on the host fails `lint`. The
# Prose and Murmure unit tests are host-only, so their wasm test files are
# linted alone.
lint-wasm:
    RUSTFLAGS="-D warnings -C debuginfo=0" cargo clippy --target wasm32-unknown-unknown --workspace --exclude ambre-server --exclude ambre-sfu --lib
    RUSTFLAGS="-D warnings -C debuginfo=0" cargo clippy --target wasm32-unknown-unknown -p ambre-trame -p ambre-toile --tests
    RUSTFLAGS="-D warnings -C debuginfo=0" cargo clippy --target wasm32-unknown-unknown -p ambre-prose --test chrome_panel --test chrome_ui --test chrome_keys --test chrome_styles --test chrome_table --test chrome_table_picker
    RUSTFLAGS="-D warnings -C debuginfo=0" cargo clippy --target wasm32-unknown-unknown -p ambre-murmure --test chrome_relay --test chrome_row_bar
    RUSTFLAGS="-D warnings -C debuginfo=0" cargo clippy --target wasm32-unknown-unknown -p ambre-sync --lib --tests
    # Each converter module as `scripts/converter_build.py` builds it: one
    # family's engine and the exports, with no loader. No line above turns an
    # engine on for wasm, so these read the exports (`ARCH-079`), and each
    # family alone, as its module compiles it.
    RUSTFLAGS="-D warnings -C debuginfo=0" cargo clippy --target wasm32-unknown-unknown -p ambre-convert --features tables --lib
    RUSTFLAGS="-D warnings -C debuginfo=0" cargo clippy --target wasm32-unknown-unknown -p ambre-convert --features pdf --lib
    RUSTFLAGS="-D warnings -C debuginfo=0" cargo clippy --target wasm32-unknown-unknown -p ambre-convert --features markup --lib
    RUSTFLAGS="-D warnings -C debuginfo=0" cargo clippy --target wasm32-unknown-unknown -p ambre-convert --features images --lib
    RUSTFLAGS="-D warnings -C debuginfo=0" cargo clippy --target wasm32-unknown-unknown -p ambre-convert --features office --lib
    RUSTFLAGS="-D warnings -C debuginfo=0" cargo clippy --target wasm32-unknown-unknown -p ambre-convert --features boards --lib
    RUSTFLAGS="-D warnings -C debuginfo=0" cargo clippy --target wasm32-unknown-unknown -p ambre-convert --features spell_en --lib
    RUSTFLAGS="-D warnings -C debuginfo=0" cargo clippy --target wasm32-unknown-unknown -p ambre-convert --features spell_fr --lib
    RUSTFLAGS="-D warnings -C debuginfo=0" cargo clippy --target wasm32-unknown-unknown -p ambre-convert --features versions --lib
    # The PowerPoint codec, which the converter module will link: no line above
    # turns its `codec` feature on for wasm.
    RUSTFLAGS="-D warnings -C debuginfo=0" cargo clippy --target wasm32-unknown-unknown -p ambre-pptx --features codec --lib
    # `test-wasm` builds the Logic, app and chrome test targets, and no other
    # wasm line compiles them, so these three lines lint them. A broken wasm
    # test build, or a warning in one, fails here.
    RUSTFLAGS="-D warnings -C debuginfo=0" cargo clippy --target wasm32-unknown-unknown -p ambre-logic --tests
    # `test-wasm` runs the Logic tests on the threaded build, which compiles
    # the tests that spawn workers (`ARCH-108`). No line above reads them. The
    # threading flags of `.cargo/config.toml` hold, so `-D warnings` goes to
    # clippy after their `-A warnings`.
    cargo clippy --target wasm32-unknown-unknown -p ambre-logic --tests -- -D warnings
    RUSTFLAGS="-D warnings -C debuginfo=0" cargo clippy --target wasm32-unknown-unknown -p ambre-app --tests
    # The test build of the belt: the development sign-in and the gallery page
    # of the visual system, which no release carries.
    RUSTFLAGS="-D warnings -C debuginfo=0" cargo clippy --target wasm32-unknown-unknown -p ambre-app --lib --tests --features ambre-app/dev-login,ambre-app/chrome-gallery
    RUSTFLAGS="-D warnings -C debuginfo=0" cargo clippy --target wasm32-unknown-unknown -p ambre-chrome --tests
    # The canvas tests run on the host, but their `cfg` gates name the wasm
    # target. This line compiles them for wasm, so a gate that drops a helper
    # the tests still call fails here, and not on the next wasm test run.
    RUSTFLAGS="-D warnings -C debuginfo=0" cargo clippy --target wasm32-unknown-unknown -p ambre-canvas --all-targets
    # The crypto unit tests run on the host, and their property tests need the
    # host-only proptest. This line compiles the rest for wasm, so a test that
    # calls proptest without the host gate fails here.
    RUSTFLAGS="-D warnings -C debuginfo=0" cargo clippy --target wasm32-unknown-unknown -p ambre-crypto --all-targets
    # The PDF tests of Toile read host-only items: proptest, the count of armed
    # fetches. This line compiles the rest for wasm, so a test that reads one
    # without the host gate fails here. The benches need criterion, host-only.
    RUSTFLAGS="-D warnings -C debuginfo=0" cargo clippy --target wasm32-unknown-unknown -p ambre-toile --tests --features pdf

# Rustdoc (native): every rustdoc warning denied, so each intra-doc link
# resolves and none points at an item the public pages hide (`ARCH-136`). The
# features are those of the host line of `lint`, so a module behind one is read
# too; keep the two lists equal. `--no-deps` documents the workspace alone.
doc:
    RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --features ambre-logic/fixtures,ambre-toile/pdf,ambre-logic/toile-pdf,ambre-pptx/codec,ambre-server/db,ambre-server/test-helpers,ambre-canvas/tokens,ambre-canvas/shaders,ambre-sync/fuzz,ambre-prose/fuzz,ambre-belt/browser

# Rustdoc (wasm): the libraries of the first line of `lint-wasm`, whose
# wasm-only modules the host build never documents. `RUSTFLAGS` is the one of
# `lint-wasm`: it drops the threading flags and their `-A warnings`.
doc-wasm:
    RUSTFLAGS="-D warnings -C debuginfo=0" RUSTDOCFLAGS="-D warnings" cargo doc --target wasm32-unknown-unknown --workspace --exclude ambre-server --exclude ambre-sfu --no-deps

# **One invocation for the whole tier.** Cargo caches a build per feature set, so
# four `cargo test` lines under four sets compile the workspace four times over
# and keep all four: 21 min from a clean tree and a `target/` of 18 GB, past the
# 10 GB the shared CI cache holds, so the job's cache is evicted about as often
# as it is restored. The union of the four sets runs every test they run, from
# one build: 10 min 40 s cold, 4.9 GB on disk.
#
# `--workspace` reaches `ambre-server` too: the package is excluded from
# `default-members` (a native target that would break a wasm32 build), which
# `--workspace` overrides.
#
# `--features ambre-logic/fixtures` reaches the fixture machinery, non-default by
# design (`ambre-spec-fixtures.md` §5: `ambre-logic` ships to wasm, so the loader
# and the driver must not be reachable from a client build). It propagates to
# `ambre-core` / `ambre-trame` / `ambre-toile`, each of which declares the
# forward. `just fixtures-check` then runs on the same tier: the belts verify the
# machinery, and the drift gate verifies the committed corpus.
#
# `--features ambre-toile/pdf` reaches the tests behind that feature
# (`logic::interop::pdf_export`, `logic::state::presentation::pdf_tests`,
# `TOILE-IO-005`). A test that never runs verifies nothing.
#
# `--features ambre-logic/toile-pdf` is the same case one crate up. That feature
# carries the handler that answers `ExportPdf` (`TOILE-IO-029`), and a run
# without it compiles the refusal arm instead.
#
# `--features ambre-pptx/codec` reaches the PowerPoint writer and its tests
# (`toile-pptx-export`). No crate turns the codec on until the converter
# module links it.
#
# `--features ambre-canvas/tokens` reaches the generator and its tests, and
# `just tokens-check` then holds the committed theme files to `tokens.ron`.
# `--features ambre-canvas/shaders` does the same for the shader IR, which
# `just shaders-check` holds to the WGSL shaders.
#
# No feature of the union is read negatively -- no `cfg(not(feature = ...))`
# names one -- so enabling all four changes no test's outcome. The other
# half is that the gated code is genuinely optional. No recipe compiles the host
# workspace with no feature, so `lint-wasm` holds that half. Its lines compile
# the client crates without `fixtures` or `tokens`. Its Logic and Trame lines
# compile `ambre-logic` and `ambre-toile` without the PDF features, which
# `ambre-app` turns on. This tier compiles `ambre-server` without `db`.
#
# `dev-login` is the one feature read negatively: a build without it refuses
# the sign-in by a bare name (`ZK-045`). The union leaves it off, so the
# refusal runs there. A second line runs the two crates that carry it, their
# integration tests included: those sign in by a bare name to reach a session.

# native tier: the whole workspace, fixture belts and PDF export included, on
# native x86_64, in one build. The call simulation of `ambre-sfu` is left to
# `test-sim`, which CI runs on a runner of its own. libtest reads `--skip` as a
# substring of the test path, and `ambre-sfu` holds the one module named `sim`.
test-native:
    cargo test --workspace --features ambre-logic/fixtures,ambre-toile/pdf,ambre-logic/toile-pdf,ambre-pptx/codec,ambre-canvas/tokens,ambre-canvas/shaders -- --skip sim::
    cargo test -p ambre-crypto -p ambre-sync --tests --features ambre-sync/dev-login
    just fixtures-check
    just tokens-check
    just shaders-check
    just locale-table-check

# Regenerate `fixtures/current/` in place and drop any artifact whose generator
# is gone (`ambre-spec-fixtures.md` section 3). The fix for a red
# `fixtures-check` is always this recipe, never a manual edit of an artifact:
# the bytes are a generator's output, not a document a person maintains. The run
# also applies the frozen retention cap (`FIXTURE-021`, `FIXTURE-026`).
fixtures:
    cargo run -p ambre-logic --features fixtures --bin ambre-fixtures -- generate

# The drift gate. Regenerates into a temporary directory, diffs against the
# committed goldens, and loads every frozen artifact through the migration path.
# Exits non-zero on any drift; runs in the CI host job.
fixtures-check:
    cargo run -p ambre-logic --features fixtures --bin ambre-fixtures -- check

# The design tokens (`ambre-spec-design-tokens.md`). `tokens.ron` is the one
# source, and the generator writes the committed `src/theme_gen.rs` and
# `src/theme.css` of `ambre-canvas`. They are committed so that every gate reads
# them, and the check below holds them to the source. The fix for a red check
# is always the rewrite, never a hand edit. `ambre-canvas/tokens` is on in the
# test-native build, so the generator's tests run there. The check builds the
# binary under the feature set of `ambre-canvas` alone. There `ambre-core` and
# `ambre-draw` lose a feature, so cargo compiles them and each crate above them
# again: the check reuses none of the Ambre crates of the test build.

# Rewrite the generated theme module and stylesheet from `tokens.ron`.
tokens-write:
    cargo run -q -p ambre-canvas --features tokens --bin ambre-tokens -- --write

# token drift: fail when a generated theme file is not what `tokens.ron` gives.
tokens-check:
    cargo run -q -p ambre-canvas --features tokens --bin ambre-tokens

# The shader IR (`ambre-spec-budgets.md` section 5). The WGSL shaders of
# `ambre-canvas/src/render` are the one source. The generator parses them on the
# host and writes the committed `src/render/shader_ir.rs`, which builds the same
# naga IR, so Main links no WGSL front end. The fix for a red check is always
# the rewrite, never a hand edit.

# Rewrite the generated shader IR from the WGSL shaders.
shaders-write:
    cargo run -q -p ambre-canvas --features shaders --bin ambre-shaders -- --write

# shader drift: fail when the generated shader IR is not what the shaders give.
shaders-check:
    cargo run -q -p ambre-canvas --features shaders --bin ambre-shaders

# The number and date forms of each locale (`ambre-spec-locale.md`), from a
# pinned CLDR. `locale-table-fetch` is the one step that reads the network: it
# refreshes `scripts/data/cldr-locale-subset.json` from the npm registry, each
# package checked against its pinned integrity. `locale-table` writes the Rust
# table from that subset, and `locale-table-check` fails, offline, on a table
# the subset does not give. No value of the table is typed by hand.
locale-table-fetch:
    python3 scripts/locale_table.py --fetch

locale-table:
    python3 scripts/locale_table.py --write

locale-table-check:
    python3 scripts/locale_table.py

# Copy one artifact out of `current/` into `frozen/`, deriving the version
# suffix from its manifest. Takes a generator name (`trame/grid_literals`),
# because which lineage keeps migration coverage is a deliberate choice.
fixtures-freeze name:
    cargo run -p ambre-logic --features fixtures --bin ambre-fixtures -- freeze {{name}}

# The scale corpora (`ambre-spec-fixtures.md` section 3). Built on demand and
# git-ignored (`FIXTURE-022`): they are multi-megabyte and reproducible from a
# seed, so git would carry them forever for a convenience the seed already gives.
# `--release` because the build is quadratic in the element count and a debug
# build turns minutes into an hour. `toile-pdf` because the deck bench cannot
# compile without Toile's PDF writer, which is behind that non-default feature.
# An artifact already on disk is kept, so a rerun costs nothing.

# scale corpora: write the git-ignored benchmark documents into `fixtures/bench/`.
fixtures-bench-corpus:
    cargo run --release -p ambre-logic --features fixtures,toile-pdf --bin ambre-fixtures -- bench-corpus

# The benches themselves, corpus first. Split from the recipe above because
# generating is minutes and re-running a bench is not: an author iterating on a
# hot path runs this one repeatedly and pays the corpus once.
#
# No CI job runs it. A figure belongs in the pull request with the machine it
# came from (`FIXTURE-023`), because `criterion` measures wall clock and a
# number from one machine means nothing on another.

# benchmarks over the scale corpora, building the corpus when it is absent.
fixtures-bench: fixtures-bench-corpus
    cargo bench -p ambre-logic --features fixtures,toile-pdf --bench scale

# A count of instructions under `callgrind` does not move between two runs, so
# unlike a time it can fail a build. The CI `instructions` job runs this; the
# ceilings and how a budget converts to one live in the script. Needs valgrind.

# instruction-count budgets: each counted operation against its ceiling.
# `shard` splits the operations as `k/n`, `k` from 0: the CI `instructions`
# job runs each shard on its own runner.
instructions shard="0/1":
    python3 scripts/instructions.py --shard {{shard}}

# The brotli of the first download and of each lazy module against its budget,
# and the raw bytes of Main and of Sync against their ceilings (`ambre-spec-budgets.md`
# section 5). Builds the release Trunk ships. `--baseline` names a measure of
# `main` to print each change against, and `--record` writes this one: the CI
# `size` job passes both.
size *flags:
    trunk build --release
    python3 scripts/wasm_size.py {{flags}}

# The relay serves the client code, so a user checks the page only against a
# digest that anyone rebuilds from the source (`ZK-038`, `ZK-039`). Each build
# extracts the commit with `git archive` into a new directory outside the
# checkout, and runs `trunk build --release` there with no cache. The two
# directories differ in depth, so a path that leaks into the bytes fails. The
# manifest and the client digest the release publishes land in
# `target/client-digest/` (`scripts/client_digest.py`). A run takes two cold
# builds. Needs the trunk that `TRUNK_VERSION` pins, and `brotli`.

# reproducible build: two clean builds of one commit give one client digest.
reproducible rev="HEAD":
    python3 scripts/client_digest.py reproduce --rev {{rev}}

# The two halves of `reproducible`, which the CI `reproducible` job runs on two
# runners: one clean build in a new directory, then the comparison of two
# manifests.

# one clean release build of `rev` in the new directory `dir`, and its manifest.
client-build dir rev="HEAD":
    python3 scripts/client_digest.py build {{rev}} "{{dir}}"

# two manifests of `client-build`: the paths whose digest differs.
client-compare first second:
    python3 scripts/client_digest.py compare "{{first}}" "{{second}}"

# The `db` feature flips the `cfg_attr(not(feature = "db"), ignore = ...)` gate
# off so the otherwise ignored tests run. Bring services up first with
# `just services-up` (CI declares them as `services:` instead).
#
# `test-helpers` is the second half: `redis_ops::lua_tests` is
# `cfg(all(test, feature = "test-helpers"))`, so its six Lua/clock tests --
# including the five that verify `SRV-006`, the strict per-client clock -- did
# not even compile under `--features db` alone. 156 tests were collected where
# 162 exist.

# db tier: server integration tests (needs postgres/redis/garage). S3_ENDPOINT
# defaults to the garage of `services-up`; the media round trip fails without it.
test-db:
    S3_ENDPOINT="${S3_ENDPOINT:-http://localhost:9000}" cargo test -p ambre-server --features db,test-helpers

# The WAL the relay writes per accepted delta, against the ceiling of its budget
# row (`ambre-spec-budgets.md` section 3). A count of bytes, not a time, so it
# can fail a build. It reads the WAL of the whole cluster, so it runs alone,
# after the db tier and never beside it. The CI `test-db` job runs it, on the
# build of `just test-db`. `runs` repeats it and holds the dearest.

# write cost: the WAL bytes per delta of the short run, under the ceiling (services up).
write-cost runs="1":
    python3 scripts/write_cost.py --runs {{runs}}

# The db tier again, against the cluster of `just cluster-up` in place of the
# one server: every key, script, broadcast and sweep of the relay holds on a
# cluster of three primaries (`SRV-252` to `SRV-255`).
test-db-cluster:
    REDIS_URL="redis+cluster://127.0.0.1:7001,127.0.0.1:7002,127.0.0.1:7003" just test-db

# The call simulation of `ambre-sfu`, which `test-native` skips: every test of
# its `sim` module, the guard of one path per seed in two processes included.
test-sim:
    cargo test -p ambre-sfu --lib sim::

# One path per seed (`CALL-053`): every test of the SFU simulation in 20
# concurrent processes, in the release build. `test-sim` runs the same guard in
# two processes.
sim-paths:
    AMBRE_SIM_PROCESSES=20 cargo test -p ambre-sfu --release sim::paths -- --nocapture

# No caller of `print!` or `eprint!` in the debug Main wasm outside
# `specs/1-Foundations/ambre-stdio.tsv`: two threads that print at once
# contend for the lock of the stream, and the main thread may not wait
# (`ARCH-119`). Reads the `dist/` of a `trunk build` without `--release`.
stdio:
    python3 scripts/wasm_stdio.py

# browser tier: the Trunk build of the whole application, served in front of a
# relay and driven through WebDriver (`crates/ambre-belt`). It needs the db-tier
# services, a Chrome and its chromedriver (`CHROMEDRIVER`, `BELT_CHROME`). One
# test at a time: each starts a relay and a browser of its own. The call test
# starts the SFU binary instead, and two browsers on fake capture devices. The
# TURN test also starts coturn (`BELT_TURNSERVER`) behind a TCP front on port
# 443 (`BELT_TURN_PORT`). `filter` goes to libtest as written: CI runs the
# belt in parts, each a set of filters in `.github/workflows/ci.yml`. The print
# gate reads the debug Main wasm the build just wrote, so it costs no build of
# its own.
# The belt signs in by a bare name, so the build turns on the development
# sign-in, which no release carries (`ZK-045`), and the gallery page of the
# visual system, which no release carries either.
test-browser *filter:
    trunk build --features dev-login,chrome-gallery
    just stdio
    cargo build -p ambre-server
    cargo build -p ambre-sfu
    S3_ENDPOINT="${S3_ENDPOINT:-http://localhost:9000}" cargo test -p ambre-belt --features browser -- --test-threads=1 {{filter}}

# The browser tier on Firefox: the same belt, driven by headless Firefox
# through geckodriver (`GECKODRIVER`, `BELT_FIREFOX`). A test that pauses a
# worker through the DevTools Protocol is ignored there. Headless Firefox on
# Linux makes its WebGL2 context through an X display, so without `DISPLAY`
# the run takes a virtual one from `xvfb-run`. Headless Firefox also runs an
# audio context only over an audio server. Without one the context stays
# `suspended`, and the meter and the gain of a call read zeros. Start a null
# sink first, as CI does; it plays nothing:
# `pulseaudio --start --exit-idle-time=-1 -n -L "module-null-sink sink_name=null" -L module-native-protocol-unix`.
test-browser-firefox *filter:
    trunk build --features dev-login,chrome-gallery
    cargo build -p ambre-server
    cargo build -p ambre-sfu
    if [ -n "${DISPLAY:-}" ]; then x=""; else x="xvfb-run --auto-servernum"; fi; S3_ENDPOINT="${S3_ENDPOINT:-http://localhost:9000}" $x cargo test -p ambre-belt --features firefox -- --test-threads=1 {{filter}}

# The call proofs on real hardware (`specs/1-Foundations/ambre-spec-call-proofs.md`). No CI
# job runs them. Each builds the page into `target/proof-dist`, then starts the relay, the SFU
# and nine headless senders here, and serves the page to one receiver. It prints each figure
# against its threshold, then one `PROOF-RESULT` line of JSON. The db-tier services must be up
# (`just services-up`). The senders capture at 30 fps. The build takes the cargo profile of
# the release, `wasm-release`, so each wasm compiles as the shipped one. It holds no
# development sign-in, so the release gate of the hook passes it (`ZK-049`, `ZK-050`): each
# participant signs in through the identity provider of the belt
# (`crates/ambre-belt/src/provider.rs`). Trunk runs no wasm-opt and minifies nothing in either
# mode. The hook writes no brotli copy here, and the proof host never serves one.
proof_build := 'trunk build --cargo-profile=wasm-release --dist target/proof-dist && cargo build -p ambre-server && cargo build --release -p ambre-sfu'
proof_env := 'BELT_DIST="$PWD/target/proof-dist" BELT_SFU="$PWD/target/release/ambre-sfu" S3_ENDPOINT="${S3_ENDPOINT:-http://localhost:9000}"'
proof_senders := '--use-fake-device-for-media-stream=fps=30'
proof_test := 'cargo test -p ambre-belt -- --ignored --exact --nocapture proof::run::a_call_proof_on_one_receiver'

# The certificate a phone trusts for `host`, the address of this machine on its network. It
# needs mkcert. Install the root that `mkcert -CAROOT` names on the phone, once.
call-proof-cert host:
    mkdir -p target/proof-cert
    mkcert -cert-file target/proof-cert/cert.pem -key-file target/proof-cert/key.pem {{host}}
    @echo "install $(mkcert -CAROOT)/rootCA.pem on the phone, and trust it"

# `Call client proofs on Android`: the paint phase and the worker phase on a phone.
call-proof-android host:
    {{proof_build}}
    PROOF_HOST={{host}} PROOF_CERT="$PWD/target/proof-cert/cert.pem" PROOF_KEY="$PWD/target/proof-cert/key.pem" BELT_CHROME_ARGS="--ignore-certificate-errors {{proof_senders}}" {{proof_env}} {{proof_test}}

# `Call client proofs on iOS`: the two phases of Android, then 30 minutes of decode.
call-proof-ios host:
    {{proof_build}}
    PROOF_HOST={{host}} PROOF_CERT="$PWD/target/proof-cert/cert.pem" PROOF_KEY="$PWD/target/proof-cert/key.pem" PROOF_DECODE_MINUTES=30 BELT_CHROME_ARGS="--ignore-certificate-errors {{proof_senders}}" {{proof_env}} {{proof_test}}

# The `Call video paint` row on a desktop with a GPU: a Chrome with a window is the receiver.
call-proof-desktop:
    {{proof_build}}
    PROOF_RECEIVER=desktop BELT_CHROME_ARGS="{{proof_senders}}" {{proof_env}} {{proof_test}}

# `Call video stall on real hardware`, on the SFU machine at `host`: the SFU and 46 synthetic
# participants here, for 10 minutes, and the four browsers that
# `scripts/call_stall_receivers.sh` serves on the other machine, named by `LOAD_DRIVERS`.
call-stall-proof host:
    cargo build --release -p ambre-sfu
    @date -u +"call stall proof, %F %H:%M UTC"
    LOAD_HOST={{host}} LOAD_SECONDS="${LOAD_SECONDS:-600}" cargo test -p ambre-sfu --release -- --ignored --exact --nocapture sim::load::load_of_one_call

# The Murmure measures on a phone (`specs/5-Murmure/features/ambre-spec-murmure-phone-measures.md`).
# No CI job runs them. `page` is `murmure`, the segment of the Logic thread, or
# `crypto`, the open and the space leave of the Sync worker. The recipe builds
# the page as the product ships, under `wasm-release`, and serves it on port
# 8000 of every address of this machine. `host` is the address the phone
# reaches. The phone runs the page on load and prints one `PHONE-MEASURE` line.
# Ctrl-C stops the server.
phone-measures page host:
    @case "{{page}}" in murmure|crypto) ;; *) echo "page is murmure or crypto, not {{page}}"; exit 2 ;; esac
    @echo "on the phone, open http://{{host}}:8000 and keep the screen on"
    NO_HEADLESS=1 WASM_BINDGEN_TEST_ADDRESS=0.0.0.0:8000 {{wasm_test_env}} cargo test --profile wasm-release --target wasm32-unknown-unknown -p ambre-{{page}} --test phone_bench -- --include-ignored --nocapture measure_on_the_phone

# The same seed on the belt's own relay: `count` messages typed as a person types them, which a
# second member counts unread. No CI job runs it. The services must be up, and the build served
# as `just test-browser` builds it. It prints one `BELT-SEED` line.
belt-seed count="5000":
    SEED_MESSAGES="{{count}}" S3_ENDPOINT="${S3_ENDPOINT:-http://localhost:9000}" cargo test -p ambre-belt -- --ignored --exact --nocapture murmure_seed::tests::seed_the_belt_relay

# The Murmure screenshots beside the mockup (`crates/ambre-belt/src/murmure_shots.rs`). No CI
# job runs them. Five headless members seed the space of `research/mockups/murmure-calls.html`
# through the belt relay and its SFU. The relay writes to `ambre_shots`, a database this recipe
# empties first in the Postgres of `just services-up`: the names of the mockup are the same on
# every run, so the user's sidebar would gather one space per run. Each state, device and theme
# writes the app shot, the mockup render and the two side by side into `target/murmure-shots`.
murmure-shots:
    trunk build --features dev-login,chrome-gallery
    cargo build -p ambre-server
    cargo build -p ambre-sfu
    docker compose exec -T postgres psql -q -U ambre -d ambre_dev -c 'DROP DATABASE IF EXISTS ambre_shots WITH (FORCE)' -c 'CREATE DATABASE ambre_shots'
    SHOTS_DATABASE_URL="postgres://ambre:ambre@localhost:5432/ambre_shots" S3_ENDPOINT="${S3_ENDPOINT:-http://localhost:9000}" cargo test -p ambre-belt -- --ignored --exact --nocapture murmure_shots::tests::write_the_murmure_shots

# The pictures of the screens of a channel in the real app, on a desktop and a phone, light and
# dark: pins, topic and category, departures, hidden group, direct message left, a ring,
# the levels of a channel. No CI job runs it. A person looks at them beside the mockups of
# `research/mockups`, `murmure-spaces.html` and `murmure-attention.html`. It writes them into
# `target/murmure-story-shots`.
murmure-story-shots:
    trunk build --features dev-login,chrome-gallery
    cargo build -p ambre-server
    cargo build -p ambre-sfu
    S3_ENDPOINT="${S3_ENDPOINT:-http://localhost:9000}" cargo test -p ambre-belt -- --ignored --exact --nocapture --test-threads=1 murmure::tests::story_shots::write_the_story_shots murmure::tests::story_shots::write_the_ring_shots murmure::tests::story_shots::write_the_level_shots

# The shared chrome screenshots beside the mockup (`crates/ambre-belt/src/chrome_shots.rs`). No
# CI job runs them. Three members seed the Prose letter, the Trame workbook and the Toile board of
# `research/mockups/shared-chrome.html` through the belt relay, and the two peers stay in each
# document while the user shoots it. The relay writes to `ambre_chrome_shots`, a database this
# recipe empties first in the Postgres of `just services-up`: the names of the mockup are the same
# on every run. Each application, state, device and theme writes the app shot, the mockup render,
# the two side by side and the measures of both into `target/chrome-shots`.
chrome-shots:
    trunk build --features dev-login,chrome-gallery
    cargo build -p ambre-server
    docker compose exec -T postgres psql -q -U ambre -d ambre_dev -c 'DROP DATABASE IF EXISTS ambre_chrome_shots WITH (FORCE)' -c 'CREATE DATABASE ambre_chrome_shots'
    SHOTS_DATABASE_URL="postgres://ambre:ambre@localhost:5432/ambre_chrome_shots" S3_ENDPOINT="${S3_ENDPOINT:-http://localhost:9000}" cargo test -p ambre-belt -- --ignored --exact --nocapture chrome_shots::tests::write_the_chrome_shots

# The seed of the phone stack (`ambre-spec-murmure-phone-measures.md section 3.2`). No CI
# job runs it. A headless Chrome opens the stack at `SEED_ORIGIN`, by default
# `https://localhost:8443`, and signs in as `user`. It fills a new channel with `count`
# messages, typed as a person types them. A second member, `<user>-watcher`, counts them
# unread. The phone signs in as `user` and opens the channel of the `PHONE-SEED` line. It
# runs on the machine that serves the stack, with a Chrome and its chromedriver. The
# authority of the stack is not trusted there, so Chrome ignores certificate errors.
phone-seed user count="5000":
    SEED_ORIGIN="${SEED_ORIGIN:-https://localhost:8443}" SEED_USER="{{user}}" SEED_MESSAGES="{{count}}" BELT_CHROME_ARGS="--ignore-certificate-errors" cargo test -p ambre-belt -- --ignored --exact --nocapture murmure_seed::tests::seed_the_phone_stack

# `cargo test` runs each wasm test module through `wasm-bindgen-test-runner`,
# named as the target's runner; the pinned nightly + rust-src
# (rust-toolchain.toml) supply `-Z build-std`. The runner must be the version of
# `wasm-bindgen` that Cargo.lock pins: the runner refuses a module another
# version wrote. `cargo install wasm-bindgen-cli --version <that version>`.
#
# The driver is headless Chrome. `scripts/wasm_driver.py` runs each command
# without `GECKODRIVER`, which the runner would prefer, and with `CHROMEDRIVER`
# or `chromedriver` on PATH. When `BELT_CHROME` names a Chrome, the script
# writes a capabilities file under `target/` that names it, unless
# `WASM_BINDGEN_TEST_WEBDRIVER_JSON` already names one. `WASM_BINDGEN_TEST_ONLY_WEB`
# skips a test module not configured for the browser, so no test runs under Node.
# The runner stops a suite at 20 s by default, and the one of `ambre-app` takes
# four minutes in CI and over five on a busy machine. So the limit is 900 s.
wasm_test_env := 'RUSTFLAGS="-Awarnings -C debuginfo=0" CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner WASM_BINDGEN_TEST_ONLY_WEB=1 WASM_BINDGEN_TEST_TIMEOUT=900 python3 scripts/wasm_driver.py'

# The same runner on the threaded build: no RUSTFLAGS, so the threading flags of
# `.cargo/config.toml` hold, and the profile drops the debug info instead. The
# runner of the pinned `wasm-bindgen` serves its page cross-origin isolated
# unless `WASM_BINDGEN_TEST_NO_ORIGIN_ISOLATION` is set, so a test that spawns
# `wasm_thread` workers gets its shared memory.
wasm_threaded_test_env := 'CARGO_PROFILE_DEV_DEBUG=0 CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner WASM_BINDGEN_TEST_ONLY_WEB=1 WASM_BINDGEN_TEST_TIMEOUT=900 python3 scripts/wasm_driver.py'

# wasm tier: cfg(wasm32) surfaces under headless Chrome.
#
# RUSTFLAGS is overridden here to drop the threading flags that
# `.cargo/config.toml` applies to every wasm32 build (+atomics, --shared-memory,
# --import-memory, ...). A shared-memory module needs a SharedArrayBuffer, which
# the browser only exposes on a cross-origin-isolated page (COOP/COEP). Older
# runners served no such headers (wasm-bindgen issue #2892), so a threaded test
# module never instantiated. The pinned runner serves them, and the Logic line
# below runs threaded; the other lines keep the single-threaded build.
#
# Setting RUSTFLAGS makes cargo ignore the `[target.wasm32-unknown-unknown]`
# rustflags entirely, so the test module is built single-threaded and loads as a
# plain WebAssembly.Memory. These are pure main-thread tests (leptos signals +
# DOM); their behaviour is identical regardless of the memory model, and the
# production build keeps its threaded codegen untouched. `-Z build-std` still
# comes from `.cargo/config.toml`, rebuilding std consistently without atomics.
# `-Awarnings` preserves the wasm warning policy.
#
# `-C debuginfo=0` is critical: the dev profile's DWARF balloons the test module
# to ~350 MB, which headless Chrome cannot compile within the runner's 20 s
# detection window ("Loading Wasm module..." hangs, then SIGKILL). Dropping
# debuginfo shrinks it to ~10 MB and the tests load instantly; stack traces are
# irrelevant for these assertion-only UI tests.
test-wasm:
    {{wasm_test_env}} cargo test --target wasm32-unknown-unknown -p ambre-trame
    {{wasm_test_env}} cargo test --target wasm32-unknown-unknown -p ambre-chrome
    {{wasm_test_env}} cargo test --target wasm32-unknown-unknown -p ambre-toile
    # The Prose unit tests are host-only (proptest, shaped fixtures): the chrome tests alone.
    {{wasm_test_env}} cargo test --target wasm32-unknown-unknown -p ambre-prose --test chrome_panel --test chrome_ui --test chrome_keys --test chrome_styles --test chrome_table --test chrome_table_picker
    # The Murmure unit tests are host-only too: the chrome relay test alone,
    # and the smoke of the phone page (`ambre-spec-murmure-phone-measures.md`).
    {{wasm_test_env}} cargo test --target wasm32-unknown-unknown -p ambre-murmure --test chrome_relay --test chrome_row_bar --test phone_bench
    # The smoke of the phone page of the Sync worker's crypto. The crate's own
    # tests run on the host.
    {{wasm_test_env}} cargo test --target wasm32-unknown-unknown -p ambre-crypto --test phone_bench
    # Every test target of the Sync worker. The metered read of a `fetch` body
    # runs on a browser stream alone (`SYNC-278`), and the worker hands its log
    # to the browser console and profile (`SYNC-305`). The Web Lock that orders
    # the renewals of the kept session runs in a browser alone (`SRV-330`). A
    # test over the native mock transport, `proptest` or `tracing` is host-only.
    {{wasm_test_env}} cargo test --target wasm32-unknown-unknown -p ambre-sync
    # Threaded: the converter respawn test spawns real workers from a Logic
    # worker (`ARCH-108`). The Logic thread runs on a shared memory in the
    # product too.
    {{wasm_threaded_test_env}} cargo test --target wasm32-unknown-unknown -p ambre-logic
    {{wasm_test_env}} cargo test --target wasm32-unknown-unknown -p ambre-app
    # The converter loader, on modules written by hand (`ARCH-079`), and on
    # the built boards module, which reads the Miro fixture (`ARCH-133`), and
    # the built versions module, which reads an earlier state (`VERSION-005`).
    python3 scripts/converter_build.py boards versions
    {{wasm_test_env}} cargo test --target wasm32-unknown-unknown -p ambre-convert --features loader --lib

    just walk-branch

# Walk over every control of the pages of `app` (`murmure`, `prose`, `toile` or
# `trame`), for each state of the user and each kind of selection (`CHROME-726`).
# It reads the look of each screen too, against `ambre-look.tsv` (`CHROME-735`),
# and each control must keep its element (`CHROME-753`). An hour or more.
# `--press-only` reads no look.
walk app *args:
    {{wasm_test_env}} python3 scripts/walk.py {{args}} ::{{app}}_walk::

# Read the look of the screens this branch changed, and press each control of
# them (`CHROME-735`). A filter names some (`just screens trame/chart`), and
# `just screens --list` prints the names. For the one screen at work, add the
# control that opens it (`just screens trame/chart --press "format > axis"`).
# `just screens ::toile_walk::` reads every screen of an application, and then a
# line of `ambre-look.tsv` that no walk meets any more fails it.
[positional-arguments]
screens *args:
    {{wasm_test_env}} python3 scripts/walk.py "$@"

# The walks each branch runs: an editor and a reader with a caret. They press
# the controls, and read no look.
walk-branch:
    {{wasm_test_env}} python3 scripts/walk.py --press-only _walk::each_branch::

# Host only: the wasm tier is `-Z build-std`-heavy and Chrome-bound, while
# `cargo-llvm-cov` and proptest run far better on host.

# Coverage (native tier): lcov baseline, non-blocking in CI.
cov:
    cargo llvm-cov --workspace --lcov --output-path lcov.info

# What a CI job keeps of `target/` between two runs (`scripts/ci_cache.py`).
# `pin-std` dates the `std` sources that `-Z build-std` compiles, so a restored
# `std` reads as fresh. `prune` drops the workspace's own artifacts before the
# cache saves, and keeps `std`, which `rust-cache` alone would delete. Neither
# is needed outside CI.

# CI cache: `pin-std` before the first build, `prune [workspace]` before the save,
# `keep-pinned` before `rust-cache` on a runner, `purge` last on `main`, and `check`, the gate
# of `ARCH-144` and `ARCH-147`.
ci-cache *args:
    python3 scripts/ci_cache.py {{args}}

# Mutation testing on the host tier (`ambre-spec-testing.md` section 2). A wasm
# or browser test costs a std rebuild or a Chrome start per mutant, so neither
# tier runs. `.cargo/mutants.toml` holds the scope and each exclusion with its
# reason. `shard` splits the run as `k/n`, `k` from 0: the CI `mutants` job runs
# each shard on its own runner. A surviving mutant exits non-zero, and its diff
# lands under `mutants.out/`. `flags` go to cargo-mutants as written: CI passes
# `--in-place`, which builds in the restored `target/` rather than in a copy.
# `round-robin` deals the mutants out one by one, so each shard holds its part of
# each crate: consecutive slices left the shards of `ambre-sync` past 90 min
# while the first two took 33 min. Both recipes build incrementally, which
# `rust-cache` turns off for the whole job: a mutant of `ambre-sync` then builds
# in 3 s, not in 13 s (measured 2026-12-23 on 4 cores).

# mutation testing: the mutants of the configured scope, one shard of them.
mutants shard="0/1" *flags:
    CARGO_INCREMENTAL=1 cargo mutants --shard {{shard}} --sharding round-robin --no-shuffle {{flags}}

# The mutants of the lines this branch changes against `base` alone. The CI
# `mutants-diff` job runs it on a pull request and blocks on a survivor.

# mutation testing: the mutants of the lines changed since `base`.
mutants-diff base="origin/main" *flags:
    git diff {{base}}...HEAD > mutants.diff
    CARGO_INCREMENTAL=1 cargo mutants --in-diff mutants.diff {{flags}}

# Each exclusion of `.cargo/mutants.toml` matches a mutant. It reads the sources
# and builds nothing, and shard 0 of the nightly `mutants` job runs it.

# mutation testing: the exclusions that match no mutant.
mutant-exclusions:
    python3 scripts/mutant_exclusions.py

# A spec states what and why; the source states how (`ambre-spec-template.md §0`).
# Shapes are the contract and stay -- `struct`, `enum`, trait and public
# signatures. Function bodies are a second, uncompiled copy that drifts: a
# `trame-ui` snippet contradicted its own sentence, and `proptest!` bodies
# described a suite that did not exist. This makes the rule mechanical.

# no implementation in the specs: fails on any function body in a ```rust fence,
# on Rust shapes left in a non-rust fence, on a disallowed fence tag (lua, ...),
# on an unterminated fence (ambre-spec-template.md section 0, Fences rule), on a
# rule cited outside its application, and on a test that cites a rule whose
# `Mechanism` does not name it (the defects listed in spec_code_citations.allow aside).
spec-code:
    python3 scripts/spec_code.py

# Ledger of the per-spec contract tables (`ambre-contract-ledger.md`), written
# by the script and by nothing else -- a hand-maintained roll-up is the same
# failure mode as a hand-maintained test list: it is wrong the first time a row
# lands without it.
# Also enforces the rules that keep `unimplemented` honest: a declared status
# value, a Story citation on every unbuilt row, and a cited `fn` that resolves.

# contract ledger: fail when the file on disk is not what the script would write.
contracts:
    python3 scripts/contracts.py

# Rewrite the ledger after a contract row changed.
contracts-write:
    python3 scripts/contracts.py --write

# The next free id of a prefix, read on main and on every branch that moved in
# the last 14 days, so two parallel stories stop taking one number. It reserves
# nothing: two sessions asking in one minute get one number, and `contracts.py`
# catches that at merge. A number above an abandoned branch's ids leaves a hole
# on main, which `contracts.py` refuses; the late branch renumbers.
[positional-arguments]
next-id *ARGS:
    @python3 scripts/next_id.py "$@"

# The corpus parsed once, for a reader that is not a human: one record per
# contract row, and the edges each row asserts. The ledger is a roll-up and drops
# the statement, the sources and the mechanism, so a tool needing a row whole
# parses the corpus again to get it back. This holds it parsed, and resolves
# every edge -- the README pillar of a `Sources` cell included, which is the one
# form no other gate reads. The two files weigh megabytes and only a tool reads
# them, so git never carries them: `index-write` builds them under `target/specs/`,
# and `spec-context` and `spec-code` build the same parse in memory.

# contract index and graph: build them in memory, fail on an edge resolving to nothing.
index:
    python3 scripts/contract_index.py

# Build the index and the graph into `target/specs/`, for a tool that reads them.
index-write:
    python3 scripts/contract_index.py --write

# The primitive gate: every site outside a test whose type holds a bare
# primitive is typed, or named by one line of
# `specs/1-Foundations/ambre-primitives.tsv` with a category and a reason
# from a closed set (`ARCH-033`). No category means "to type later". A line
# that names no site fails too (`ARCH-034`). It prints the lines per category.
#
# The gate reads the code through rustc. It builds the driver of
# `crates/ambre-primitives/driver` on the pinned nightly, which needs the
# `rustc-dev` and `llvm-tools` components. Then it reads the compile lines of `lint` and
# `lint-wasm` from this file and runs each as `cargo check`, the driver in
# place of rustc. So the gate reads each unit clippy lints, under the same
# target, `cfg` and feature set (`ARCH-050`). Clippy holds the wrapper of the
# lint, so the gate makes cargo compile each workspace unit again; the
# dependencies stay fresh in the shared target directory. A `.rs` file no
# compile reads fails.
#
# `--unwrap-strict` runs the strict unwrap report on the same records, and
# prints both verdicts whatever the first says. CI runs this recipe alone,
# since it holds both.
#
# This recipe reads the crates of the change alone: each crate that owns a
# file changed since the merge base with `origin/main`, committed or not, and
# each crate a changed allowlist line names (`ARCH-141`). It judges their
# sites and their lines, and no other crate's. A crate that depends on a
# changed one is not read again, and the checks that join every crate wait
# (`ARCH-142`). `primitives-full` reads the whole workspace; CI runs it once a
# day on `main`, and catches a site an upstream change broke (`ARCH-143`).
#
# The same run holds the crate boundaries (`ambre-spec-architecture.md`
# section 2). The driver refuses a resolved path that reaches what its part of
# the workspace must not, and the judge reads the graph `cargo metadata`
# resolves: two instances, the network from the worker, one wire definition.
# The driver also reads types and bodies: a generator's reads, a request id, a
# payload in a relay log. The judge counts the launcher's wiring over every
# unit: one engine start, a relay that drains, a fatal latch per failure.
primitives:
    cargo run -q -p ambre-primitives -- check --unwrap-strict --changed

# The primitive gate over the whole workspace, every check, every line: the
# daily CI run, and a run by hand before a change to the gate lands.
primitives-full:
    cargo run -q -p ambre-primitives -- check --unwrap-strict

# The unwrap report (`ARCH-073`). It refuses a newtype unwrapped early inside
# a body, unless a line of `specs/1-Foundations/ambre-unwrap.tsv` names its
# key with a count and a reason. In strict mode, an unlisted key, a line over
# its count and a stale line all fail. CI runs it through `primitives`; this
# recipe runs it alone, on a compile of its own.
unwrap:
    cargo run -q -p ambre-primitives -- unwrap --strict

# The driver of the primitive gate: its format, its clippy and its fixture
# tests, which compile fixture crates through it (`ambre-spec-testing.md`
# section 2). It is a workspace of its own, which no line of `lint` reads, so
# this recipe holds it. Cargo reads its configuration from the root of the
# disk (`-C /`), since the `build-std` key of `.cargo/config.toml` would link a
# second `std` beside the one of `rustc_driver`. The recipe starts at the root
# of the repository, so rustup picks the pinned toolchain and no line names
# one (`ARCH-075`). Needs the `rustc-dev` and `llvm-tools` components.
primitives-driver:
    cargo fmt --manifest-path crates/ambre-primitives/driver/Cargo.toml --check
    cargo -Z unstable-options -C / clippy --release --all-targets --manifest-path "{{justfile_directory()}}/crates/ambre-primitives/driver/Cargo.toml" -- -D warnings
    cargo -Z unstable-options -C / test --release --manifest-path "{{justfile_directory()}}/crates/ambre-primitives/driver/Cargo.toml"

# The command gate (`ARCH-148`): each variant of a command type of Prose, Trame,
# Toile and Murmure is built by a view, a chrome or the launcher, or excused by
# one line of `specs/1-Foundations/ambre-commands.tsv`. It runs the driver of
# the primitive gate over the shipped Wasm build of six crates. The same pass
# holds each value a sent command carries to a control, and each event the page
# receives to a view (`ARCH-153`), and refuses a stale page of the ways in to
# each application (`ARCH-154`).

# each command, and each value it carries, has a control, or a line that says why.
commands:
    cargo run -q -p ambre-primitives -- commands

# The same run writes the page of the ways in of each application (`ARCH-154`),
# after a command, its keys, its name or a place that shows it changed.
ways-in-write:
    cargo run -q -p ambre-primitives -- commands --write

# Remove the lines that name no site, after a value was typed. No recipe adds
# a line: a new one is a hand edit a reviewer reads (`ARCH-035`).
primitives-prune:
    cargo run -q -p ambre-primitives -- --prune

# How a spec is built, not what it quotes: prose share and line length, both
# capped for every spec, production markers in a feature document, the schema
# document's budgets, and every container built in the code present in the
# schema table.

# spec shape: prose share (words), line length, feature-document markers, schema
# budgets, containers.
spec-shape:
    python3 scripts/spec_shape.py

# A contract row is seven columns, and four of them answer a reviewer rather than
# a reader: where the rule comes from, which mechanism holds it, what that leaves
# open, and where it stands. They are why the table is trustworthy, and why one
# row wraps over four screen widths. This prints the same rows reduced to the
# three a reader asks for, from the parser every gate shares (`scripts/corpus.py`),
# so the view can never state a rule the ledger does not. It writes nothing: a reading view
# on disk is a second copy of every rule, free to go stale.

# reading view of one spec's contract: the id, the kind, the rule.
spec-read FILE:
    python3 scripts/spec_read.py {{FILE}}

# A session that needs one function opens `lib.rs`, then a `mod.rs`, then
# another, to find the file that holds it. `ARCH-135` makes each of those files
# a table of contents with one purpose line per `mod`, so this prints the tree
# and the purposes whole, through the parser of `module_layout.py`. A crate
# answers as `ambre-prose` or `prose`; a path such as `logic::document` prints
# that subtree alone, and `--tests` keeps the test modules. It writes nothing.

# module tree of one crate: each module, its file, its purpose line.
[positional-arguments]
map CRATE *ARGS:
    @python3 scripts/module_map.py "$@"

# A session looks a term up in the specs with `grep -r`, and each hit on a
# contract row returns all seven columns. This prints, per hit on a row, the
# id, the Kind and the Statement, and per hit in prose, the heading above the
# line and the line alone. It reads the corpus through `scripts/corpus.py`,
# caps the output at 40 hits, prints the total, and never reads `audits/`.

# search the specs: a substring, or a regex under `--regex`; `--file GLOB` narrows.
[positional-arguments]
find *ARGS:
    @python3 scripts/spec_find.py "$@"

# Building one rule means reading the rule, the design that produced it, the rows
# it must not break and the mechanism that would catch it. Today that is the whole
# document plus every document it cites, and nothing says which paragraph mattered.
# This compiles the closure of one id from the index and the graph, so only the
# documents those two name are opened. At the median it is a third of a full read.
# It writes nothing, for the reason `spec-read` writes nothing.

# everything one contract row needs, and nothing else.
spec-context ID:
    python3 scripts/spec_context.py {{ID}}

# What the closure costs over the whole corpus: the least, the median, the most.
spec-context-cost:
    python3 scripts/spec_context.py --all

# The roadmap rows of one story, by part of its name in any case, under their
# headings, then the items of section 1 that say how a story is ticked. A session
# reads this before the closure below, instead of the first screens of the file.
story NAME:
    python3 scripts/story.py "{{NAME}}"

# Work starts at a story, and the closure above starts at an id. The join is
# already written: a gap that can close names the Story it lands with, and the
# graph carries that citation as an edge. This takes the name, by its wording or
# by its phase code, and compiles every row landing with it. A block two rows
# share is quoted once and named after. A story landing no row says so: the rules
# it writes do not exist yet. The cost goes to standard error, and says when the
# story is cheaper read whole.

# everything one story of the roadmap needs, one closure per row it lands.
spec-context-story NAME:
    python3 scripts/spec_context.py --story "{{NAME}}"

# The three answers under a contract table are one paragraph to a reader, so the
# cap is 150 words: six sentences under the 25-word cap. What fills them when
# nothing holds them is the document's own history -- which conjunction came
# apart, what the pass added, which row carried which half. That is a commit
# message, and the second metric refuses it.

# the answers under a contract table: how many words they spend, and whether any
# line writes the document's own history.
spec-answers:
    python3 scripts/spec_answers.py

# `ai/ambre-writing-style.md` ended on "No script checks this file [...] It is a
# review rule, and review rules drift." It drifted: a Rust comment reached the
# tree with a metaphor, a passive and a 33-word sentence, and no check saw any of
# it. This holds the half a script can hold: printable ASCII, Latin
# abbreviations, sentence and paragraph length, the banned terms and the empty
# openers. Every one is a hard error, so a new file and a new comment start
# clean. Metaphor, ambiguous pronoun and "why, never what" stay a human read.

# writing style: the mechanical half of `ai/ambre-writing-style.md`.
prose:
    python3 scripts/prose.py

# Each application freezes, under its compiled `SCHEMA_VERSION`, the key set and
# the value types a build writes. A belt in the crate holds a build against that
# text, and the belt alone is weak: regenerating the section in place turns it
# green with the version never raised, while every peer on the old version reads
# a document it cannot parse. A section is the record of what one version wrote,
# so this refuses any section the base revision carries whose body moved. Pass
# `--base` to name another revision. A section binds only from the first release
# on: while no `git tag` matches `v[0-9]*`, no peer holds a document written
# under any section, so this reads no base and holds the pairing of each freeze
# with its belt alone (`SCHEMA-019`). A shallow clone with no tag at all cannot
# tell a release from none, so this refuses it: run `git fetch --tags --force`.

# append-only schema freezes: a released shape section never moves.
schema-freeze:
    python3 scripts/schema_freeze.py

# A frozen artifact outlives its generator, so the tree of a later commit cannot
# show where it came from. Its freeze commit can: the freeze must sit in the bump
# commit (`DOCFILE-008`), its bytes must be the outgoing writer's run from a seed
# (`FIXTURE-005`), and that writer must read no file (`FIXTURE-032`). A rerun
# builds the generator at an old commit, so only the artifacts the base lacks are
# read. Pass `--all` to read every one, and `--base` to name another revision.

# each new frozen artifact traced to its seed at the commit that froze it.
freeze-provenance:
    python3 scripts/freeze_provenance.py

# A rule reads `verified` on a test that builds the command by hand, while the
# key of that command does nothing. This gate follows the tests of each surface
# row to the event they send (`ARCH-149`). It holds the rows a change adds or
# edits, and every row of a caught-up application. It reads text and builds
# nothing: under 2 s on 2026-12-26. `--report 2-Trame` prints the answer of
# each row of one application.

# each changed surface row proved from a real key, press or menu entry.
entry-proof *flags:
    python3 scripts/entry_proof.py {{flags}}

# The boundaries neither rustc nor cargo reads, held by a scan of the text: a
# stylesheet, a page, a shader and a string. The driver of `just primitives`
# holds every crate boundary and code rule that rustc and cargo read. The crate
# table of the architecture spec and the README crate map are read against the
# manifests (`ARCH-106`). `just primitives` refuses a line of `lint` that
# compiles nothing, so the table check lives here.
crate-boundaries:
    python3 scripts/crate_boundaries.py
    python3 scripts/crate_table.py
    python3 scripts/vendored_crates.py

# Each crate of `vendor/` with an `ambre.patch` is the crate of crates.io plus
# that patch, byte for byte. Offline: the gate reads pinned figures of the
# published crate, and the cargo cache when it holds the tarball (`PATCH.md`).
vendored-crates:
    python3 scripts/vendored_crates.py

# The catalogue of words (`SETTINGS-076`): no word of the interface carries its
# French in the code, and `fr.po` holds no entry that no word reads. A word with
# no French fails the build of `ambre-commands`, not this gate. After a merge of
# a branch written before the catalogue, `python3 scripts/po_catalogue.py
# --migrate` moves its French into `fr.po`.
po-check:
    python3 scripts/po_catalogue.py

# The module layout (`ARCH-135`): each `lib.rs` and `mod.rs` a table of
# contents, a purpose line on each `mod`, and a budget of lines per production
# file. A crate the script holds fails on a breach; the others are reported.
module-layout:
    python3 scripts/module_layout.py

# The keys of the three allowlists rewritten after a move of items to another
# file or module (`ARCH-135`). It pairs a stale line with the one unlisted site
# of the same item, and adds and removes no line.
primitives-rekey:
    cargo run -q -p ambre-primitives -- --rekey

# No format converter in the Main instance or the Sync worker: each lives in
# the converter module, fetched on the first conversion (`ARCH-078`). Read from
# the graph cargo resolves for each instance on the wasm target.
converter-boundary:
    python3 scripts/converter_boundary.py

# The checks in `scripts/` guard every Rust comment, every document and every
# contract row, and nothing guarded the checks. Three defects shipped in the
# prose one, and the worst produced no symptom: a table row left the reader's
# result, so the hard rules never read it. A check that reads nothing and a
# check that is satisfied look alike from outside, which is what these hold,
# one test file per script. `test_corpus.py` holds one fixture document that
# every gate reads through `scripts/corpus.py`, the same way.

# what each check in `scripts/` reads, and what it refuses.
test-scripts:
    python3 -m unittest discover -s scripts

# Commit messages: each commit `git rev-list` names from these arguments, held to
# `ai/ambre-git-strategy.md` as the commit hook holds one message.
commits *revs:
    python3 scripts/commit_msg.py --revs {{revs}}

# The corpus cites a document by its name and, half the time, by a section of it.
# Nothing resolved either, so splitting a spec left every stale citation silent:
# `prose-engine` pointed at no document for as long as three Prose specs have
# existed, and renumbering a spec broke every coordinate aimed at it in silence.
# This reads the name, asks whether the file is there, and asks the file whether
# it has that section.

# citation resolution: every document and section cited exists.
spec-refs:
    python3 scripts/spec_refs.py

# What the product does today, one row per feature document. The roadmap holds
# what is left to do, and a feature built by three stories across two epics
# appears nowhere whole in it. The inventory carries no fact of its own, so it is
# generated: this regenerates it in memory and fails when the file on disk
# differs, which is what stops a spec edit from leaving a stale product surface.
# It also reads the rows against the header, and fails on a document that claims
# `implemented` beside a row that is not built.

# feature inventory: generated from the feature documents, and never stale.
inventory:
    python3 scripts/feature_inventory.py

# Rewrite each application's inventory after a feature document changed.
inventory-write:
    python3 scripts/feature_inventory.py --write

# The toolchain is one file: `rust-toolchain.toml`, a dated nightly that moves by
# a roadmap story alone (`ARCH-075`). A toolchain named in any other file builds
# part of the workspace on another compiler, and a bump would miss it. `fuzz/`
# inherits the root file through the directory lookup of rustup. The script
# lists what it refuses.

# toolchain pin: no file but `rust-toolchain.toml` names a toolchain or a channel,
# and a date moved since `origin/main` is named by a story row. Needs the base
# branch fetched, as `schema-freeze` does.
toolchain-pin:
    python3 scripts/toolchain_pin.py

# ceiling raise: a ceiling or a budget of `scripts/wasm_size.py` above its
# value on `origin/main` needs a story row that names the new figure and the cut
# tried first (`ARCH-095`). Lowering is free. Needs the base branch fetched.
ceiling-raise:
    python3 scripts/ceiling_raise.py

# A tier result speaks for the image `docker-compose.yml` pins and for no other
# (`ambre-spec-testing.md section 4`). A tag such as `8-alpine` moves to each new
# release under the same text, and the services of a CI job repeated the tags by
# hand. The script refuses an image with no digest, a tag that is not one
# release, and a CI service that differs from the compose image (`ARCH-087`,
# `ARCH-088`).

# service pins: each image names one version and one digest, and CI runs the compose images.
service-pins:
    python3 scripts/service_pins.py

# `actions/checkout` writes the job token into `.git/config` by default, where
# each later step of the job reads it, the build script of a dependency
# included. No job pushes, so each checkout sets `persist-credentials: false`.
# A step that keeps the token names the reason: `Checkout to push: <reason>`
# (`ARCH-113`). The script lists what it refuses.

# checkout credentials: no checkout keeps the job token on disk without a named reason.
checkout-credentials:
    python3 scripts/checkout_credentials.py

# A converter test reads files that sit beside the code, and nothing said where
# they came from: a user document attached to an upstream bug report, or a file
# under a licence the repository cannot carry, passed review unseen. Each input
# under a `fixtures` directory of a crate has one line in `fixtures/THIRD_PARTY.md`
# or `fixtures/AUTHORED.md`, an oracle, and a size under the cap of its budget
# row (`ambre-spec-interop.md` section 1.4). The script lists what it refuses.

# fixture provenance: each interop input file has one provenance line, an oracle, and fits the cap.
fixture-provenance:
    python3 scripts/fixture_provenance.py

# Supply chain + capability wall. `deny.toml` sets `[graph] all-features = true`,
# so optional dependencies (the `fixtures` feature's `ambre-crypto` edge) are part
# of the graph being checked rather than invisible to it. No network build: this
# reads `Cargo.lock` and the advisory database only. A wrapper no edge of the
# graph matches is an error, not a warning: it grants a capability to a crate
# that no longer takes it, so the day one does no one reviews the edge.

# cargo-deny: advisories, licences, sources, and the ZK capability bans.
deny:
    cargo deny check --deny unused-wrapper

# ProVerif over each model of `ambre-crypto`: the call sender keys (`CALL-142`) and
# the wrap of a document key (`SYNC-349`). A model sits beside the code it models,
# and a test of that crate ties its labels to the code. A query ProVerif cannot
# prove reads `is false` or `cannot be proved`, so the recipe fails unless every
# result line reads `is true`. A model that does not parse exits non-zero and fails
# too. CI builds ProVerif 2.05 from its tarball.

# ProVerif: every query of every model is true.
proverif model="":
    #!/usr/bin/env bash
    set -euo pipefail
    # No model named: every model of `crates/ambre-crypto/proofs`, each held
    # to the same reading.
    if [ -n "{{model}}" ]; then models=("{{model}}"); else models=(crates/ambre-crypto/proofs/*.pv); fi
    for model in "${models[@]}"; do
        out="$(proverif "$model")"
        results="$(printf '%s\n' "$out" | grep '^RESULT' || true)"
        printf '%s: %s\n' "$model" "$results"
        # A bare `query event(...)` is a sanity witness: it must read `is false`, a
        # trace that reaches the event. Every other query must read `is true`.
        total="$(printf '%s\n' "$results" | grep -c '^RESULT' || true)"
        proved="$(printf '%s\n' "$results" | grep -v '^RESULT not event(' | grep -c ' is true\.$' || true)"
        reached="$(printf '%s\n' "$results" | grep '^RESULT not event(' | grep -c ' is false\.$' || true)"
        witnesses="$(printf '%s\n' "$results" | grep -c '^RESULT not event(' || true)"
        if [ "$total" -eq 0 ] || [ "$witnesses" -eq 0 ] || [ "$witnesses" -ne "$reached" ] \
            || [ "$total" -ne "$((proved + reached))" ]; then
            printf '%s\n' "$out" >&2
            echo "proverif: $model: $proved proved, $reached of $witnesses witnesses reached, $total queries" >&2
            exit 1
        fi
    done

# The fuzz lockfile holds each crate it shares with the workspace at the
# version the workspace ships (`scripts/fuzz_lock.py`).
fuzz-lock:
    python3 scripts/fuzz_lock.py

# cargo-fuzz: each untrusted reader, for `seconds` apiece (`ambre-spec-testing.md
# section 2`). The targets live in `fuzz/`, a workspace of its own, so the
# sanitizer flags never reach the main build. A crash stops the run and leaves
# its input under `fuzz/artifacts/`.
#
# The target is the host triple of the pinned `rustc`, never the default of
# `cargo-fuzz`: that default is the triple `cargo-fuzz` itself was built for.
# The prebuilt binary CI installs is a musl one, and a musl target links libc
# statically, which the address sanitizer refuses when `build-std` rebuilds
# `core`.
fuzz seconds="60": fuzz-lock
    cd fuzz && host="$(rustc -vV | sed -n 's/^host: //p')" && for target in wire_decode docfile formula markdown sealed trame_file toile_file prose_import word excel opendocument powerpoint peer_state; do cargo fuzz run --target "$host" "$target" -- -max_total_time={{seconds}} -rss_limit_mb=2048 -timeout=10 || exit 1; done

# The Docker daemon, started when it is down (`scripts/docker_up.py`), then the
# backing services. The one entry point of a cloud session, where the daemon is
# stopped and Docker Hub refuses anonymous pulls: the script routes them through
# Google's mirror.
docker-up:
    python3 scripts/docker_up.py
    just services-up

# Local convenience: bring the db-tier backing services up, the object store
# prepared. A stopped daemon is named, with the recipe that starts it: no backing
# service ever runs on the host in its place (`ai/ambre-testing.md`).
services-up:
    @docker info > /dev/null 2>&1 || { echo "error: the Docker daemon is not running. Run 'just docker-up', which starts it and the services. Never run postgres or redis on the host instead (ai/ambre-testing.md)." >&2; exit 1; }
    docker compose up -d postgres redis
    just garage-up

# The object store alone: the Garage of `docker-compose.yml`, with its layout,
# the dev key, the bucket and the CORS rule (`scripts/garage_init.py`). CI runs
# this recipe; postgres and redis are services there.
garage-up:
    docker compose up -d garage
    python3 scripts/garage_init.py

# The Redis cluster of three primaries (`SRV-252` to `SRV-255`): the nodes of
# the `cluster` profile of `docker-compose.yml`, joined once
# (`scripts/redis_cluster_init.sh`). CI runs this recipe too.
cluster-up:
    docker compose --profile cluster up -d redis-cluster-1 redis-cluster-2 redis-cluster-3
    bash scripts/redis_cluster_init.sh

# Local convenience: tear the db-tier backing services down, the cluster too.
services-down:
    docker compose --profile cluster down

# The self-hosted stack of `deploy/compose/` on this machine, for the browser
# tier (`SRV-310`). It takes ports 80, 443 and 3481 of the host. Its `.env`
# names `localhost`, a certificate of Caddy's own authority, the sign-in by
# bare name and loopback peers for TURN, which a deployment never sets.
selfhost := 'docker compose -f deploy/compose/compose.yml --env-file target/selfhost/.env -p ambre-selfhost-test'

# Build and start the self-hosted stack under test, then wait for its page and its relay.
# The served client must hold the link key of the `.env` in its slot (`SRV-369`),
# and the store must answer under `store.localhost` alone (`SRV-392`). TURN must
# refuse each private peer and grant the media address of the SFU (`SRV-396`), and
# the front must hand a TLS hello that names no server to the page (`SRV-416`).
# Each run drops the stack left by an earlier one with its volumes, then writes
# fresh secrets: CI restores `target/` from its cache, and an `.env` kept from an
# older `setup.sh` lacks the secrets added since. The front of the test listens on
# 127.0.0.1 alone: some GitHub runners hold 127.0.0.2:443 for a proxy of their own,
# and a socket there refuses the bind on every address (run 51459157996).
selfhost-up:
    mkdir -p target/selfhost
    docker compose -p ambre-selfhost-test down -v --remove-orphans
    rm -f target/selfhost/.env
    { AMBRE_ENV_FILE="$PWD/target/selfhost/.env" sh deploy/compose/setup.sh localhost 127.0.0.1 internal && printf 'AMBRE_DEV_MODE=true\nAMBRE_DEV_LOGIN=1\nTURN_LOOPBACK_PEERS=--allow-loopback-peers\n' >> target/selfhost/.env; }
    sed 's/^\( *\)listen 443;/\1listen 127.0.0.1:443;/' deploy/compose/nginx.conf > target/selfhost/nginx.conf
    grep -q 'listen 127.0.0.1:443;' target/selfhost/nginx.conf
    printf 'AMBRE_FRONT_CONF=%s\n' "$PWD/target/selfhost/nginx.conf" >> target/selfhost/.env
    {{selfhost}} up -d --build
    python3 scripts/selfhost_wait.py "{{selfhost}}"
    THREAD_LINK_KEY=$(sed -n 's/^THREAD_LINK_KEY=//p' target/selfhost/.env) python3 scripts/link_key.py served https://localhost --insecure
    python3 scripts/store_origin.py served https://localhost https://store.localhost --insecure
    python3 scripts/host_reach.py probe 127.0.0.1:3478 "$(sed -n 's/^TURN_SECRET=//p' target/selfhost/.env)" 127.0.0.1
    python3 scripts/host_reach.py front 127.0.0.1:443

# Every browser reaches the stack from the loopback, and the relay admits 10 sockets a
# minute from one address. So each test runs alone, a minute after the one before it.

# `SRV-310`, `CALL-042`: the browser tier against the self-hosted stack, which it then removes.
selfhost-test: selfhost-up
    for t in prose::tests::the_self_hosted_stack_serves_two_members_one_document murmure::tests::a_call_on_the_self_hosted_stack_reaches_the_sfu_over_udp murmure::tests::a_call_on_the_self_hosted_stack_reaches_the_sfu_through_turn_on_443; do BELT_CHROME_ARGS=--ignore-certificate-errors SELFHOST_ORIGIN=https://localhost cargo test -p ambre-belt -- --ignored --exact "$t" || exit 1; sleep 61; done
    {{selfhost}} down -v

# The state and the last log lines of each container of the self-hosted stack under test.
# CI prints them when a step of the stack fails, so a refused connection names the
# container that did not come up. The front takes port 443 of the host, so the
# sockets on it name whatever else held the port.
selfhost-logs:
    sudo -n ss -tanp '( sport = :443 )' || ss -tan '( sport = :443 )' || true
    {{selfhost}} ps -a
    {{selfhost}} logs --no-color --timestamps --tail=200

# Stop the self-hosted stack under test and drop its volumes.
selfhost-down:
    {{selfhost}} down -v

# The chart of `deploy/chart/`, rendered under three sets of values and held to
# its rules: no root, no capability, no secret in a value, the SFU on the
# network of its node, the store images of the compose file, the flow table of
# the NetworkPolicies, and the release workflow that pins each image by digest
# (`scripts/chart.py`). Needs Helm.
chart-check:
    python3 scripts/chart.py check

# `SRV-309`, `CALL-141`, `SRV-402`: the chart on a local kind cluster, from the images that
# `just selfhost-up` built, then the browser tier through its web server on
# port 443 of the host. The media of a call must reach the address of the node.
# Between the two, two probe pods find each store and the relay refused
# (`SRV-352`). Before the install, each node holds an address inside the
# blocks of the test values, where the web server reaches the signalling of the
# SFU (`SRV-361`). The served client holds the link key of the Secret
# (`SRV-365`). Last, the recipe writes the development key, then an empty key,
# into the Secret, and the restarted web pod stops before Caddy each time
# (`SRV-368`). The cluster is deleted on exit, and its state printed first on
# a failure.
chart-test:
    #!/usr/bin/env bash
    set -euo pipefail
    kube="--context kind-ambre-chart"
    just _chart-kind-up
    trap 'status=$?; [ $status -eq 0 ] || { kubectl $kube get pods -o wide; kubectl $kube describe pods | tail -n 80; for p in $(kubectl $kube get pods -o name); do kubectl $kube logs --all-containers "$p" | tail -n 40; done; }; kind delete cluster --name ambre-chart; exit $status' EXIT
    kind load docker-image --name ambre-chart ambre-relay:local ambre-sfu:local ambre-web:local ambre-init:local
    # The relay takes the seed of the `.env` of `just selfhost-up`, and the web pod patches its key.
    THREAD_LINK_SEED=$(sed -n 's/^THREAD_LINK_SEED=//p' target/selfhost/.env) THREAD_LINK_KEY=$(sed -n 's/^THREAD_LINK_KEY=//p' target/selfhost/.env) sh deploy/chart/secret.sh ambre-test | kubectl $kube apply -f -
    python3 scripts/chart.py nodes kubectl $kube
    helm --kube-context kind-ambre-chart install ambre deploy/chart/ambre -f deploy/chart/test/values.yaml --wait --timeout 15m
    just _chart-reaches
    python3 scripts/chart.py probe kubectl $kube
    python3 scripts/chart.py link-key served https://localhost --insecure kubectl $kube
    python3 scripts/store_origin.py served https://localhost https://store.localhost --insecure
    SELFHOST_ORIGIN=https://localhost cargo test -p ambre-belt -- --ignored --exact tls_front::tests::the_web_front_negotiates_the_hybrid_group
    node=$(kubectl $kube get nodes -o jsonpath='{.items[0].status.addresses[?(@.type=="InternalIP")].address}')
    for t in prose::tests::the_self_hosted_stack_serves_two_members_one_document murmure::tests::a_call_on_the_self_hosted_stack_reaches_the_sfu_over_udp; do sleep 61; BELT_CHROME_ARGS=--ignore-certificate-errors SELFHOST_ORIGIN=https://localhost SELFHOST_MEDIA_HOST="$node" cargo test -p ambre-belt -- --ignored --exact "$t"; done
    python3 scripts/chart.py link-key refuse kubectl $kube

# `SRV-356`: the chart test of a release, on a kind cluster of its own. It
# verifies the provenance of each image of LIST by its digest, against the tag
# REF and the commit SHA, then pulls it and saves it for one platform, then
# loads each archive into kind (`SRV-376`), then installs the chart. The
# released client signs in by no bare name (`ZK-045`), so the browser tier
# stays on `just chart-test`. The released web image pins no link key: its pod
# patches the fresh key of the test Secret into a copy of the client
# (`SRV-365`). The recipe then reaches the relay through that web server, and
# finds the key of the Secret in the served client. Before the install, it
# audits the client files of the web image against MANIFEST, the manifest the
# release published (`ZK-064`).
chart-test-release LIST REF SHA MANIFEST:
    #!/usr/bin/env bash
    set -euo pipefail
    archives=target/release-images
    rm -rf "$archives"
    python3 scripts/image_provenance.py pull "{{LIST}}" --source-ref "{{REF}}" --source-digest "{{SHA}}" --archives "$archives"
    # The client the web image serves is the client of the published manifest (`ZK-064`).
    served=target/release-web
    rm -rf "$served" && mkdir -p "$served"
    web=$(docker create ambre-web:local)
    docker cp "$web":/srv/ambre/. "$served"/
    docker rm "$web" >/dev/null
    python3 scripts/client_digest.py audit "$served" "{{MANIFEST}}"
    kube="--context kind-ambre-chart"
    just _chart-kind-up
    trap 'status=$?; [ $status -eq 0 ] || { kubectl $kube get pods -o wide; kubectl $kube describe pods | tail -n 80; }; kind delete cluster --name ambre-chart; exit $status' EXIT
    for archive in "$archives"/ambre-relay.tar "$archives"/ambre-sfu.tar "$archives"/ambre-web.tar "$archives"/ambre-init.tar; do kind load image-archive --name ambre-chart "$archive"; done
    sh deploy/chart/secret.sh ambre-test | kubectl $kube apply -f -
    helm --kube-context kind-ambre-chart install ambre deploy/chart/ambre -f deploy/chart/test/values.yaml --wait --timeout 15m
    just _chart-served

# `SRV-450`: the chart of a release as an operator installs it, after the
# chart job pushed it. LIST holds the images and the chart of the release.
# `chart-pull` verifies every line, then pulls the chart at VERSION and checks
# that the registry served the attested digest. The node of a fresh kind
# cluster pulls each image from the registry by the digest the chart pins,
# with the registry login of the runner when it holds one. The recipe then
# reaches the relay through the web server, and finds the key of the Secret in
# the served client (`SRV-365`).
chart-test-registry LIST REF SHA VERSION:
    #!/usr/bin/env bash
    set -euo pipefail
    chart=target/release-chart
    rm -rf "$chart"
    python3 scripts/image_provenance.py chart-pull "{{LIST}}" --source-ref "{{REF}}" --source-digest "{{SHA}}" --version "{{VERSION}}" --dest "$chart"
    kube="--context kind-ambre-chart"
    just _chart-kind-up
    trap 'status=$?; [ $status -eq 0 ] || { kubectl $kube get pods -o wide; kubectl $kube describe pods | tail -n 80; }; kind delete cluster --name ambre-chart; exit $status' EXIT
    # A package of a first release can still be private: the node then pulls
    # with the login of the runner, through the default service account.
    if grep -q '"ghcr.io"' "$HOME/.docker/config.json" 2>/dev/null; then
        kubectl $kube create secret generic ghcr-pull --type=kubernetes.io/dockerconfigjson --from-file=.dockerconfigjson="$HOME/.docker/config.json"
        kubectl $kube patch serviceaccount default -p '{"imagePullSecrets":[{"name":"ghcr-pull"}]}'
    fi
    sh deploy/chart/secret.sh ambre-test | kubectl $kube apply -f -
    python3 scripts/chart.py nodes kubectl $kube
    helm --kube-context kind-ambre-chart install ambre "$chart/ambre-{{VERSION}}.tgz" -f deploy/chart/test/values.yaml -f deploy/chart/test/registry.yaml --wait --timeout 15m
    just _chart-served

# The kind cluster of a chart test, created fresh.
_chart-kind-up:
    kind delete cluster --name ambre-chart
    kind create cluster --name ambre-chart --config deploy/chart/test/kind.yaml --wait 180s

# The relay answers through the web server of the chart test on port 443.
_chart-reaches:
    #!/usr/bin/env bash
    set -euo pipefail
    for _ in $(seq 60); do curl -skf -o /dev/null https://localhost/api/auth/config && break; sleep 5; done
    curl -skf -o /dev/null https://localhost/api/auth/config

# The relay answers, and the served client holds the link key of the Secret (`SRV-365`).
_chart-served:
    just _chart-reaches
    python3 scripts/chart.py link-key served https://localhost --insecure kubectl --context kind-ambre-chart

# `SRV-354`, `SRV-355`, `SRV-356`: each job that pushes an image attests its
# digest and alone holds the signing token, and the chart test of a release
# verifies each image before it pulls one (`scripts/image_provenance.py`).
image-provenance:
    python3 scripts/image_provenance.py check

# `ZK-057`, `SRV-369`: no release build names a link key, each build of the
# web image checks that its slot is empty, the init image carries the patch,
# and the compose web server serves the copy that `link-key` patches
# (`scripts/link_key.py`).
link-key:
    python3 scripts/link_key.py lint

# The object store of the compose stack answers under an origin of its own,
# and each of its answers is bytes to save (`SRV-392`, `SRV-393`). The chart
# holds the same rules in `just chart-check`.
store-origin:
    python3 scripts/store_origin.py lint

# The TURN server of the compose stack refuses every private, loopback and
# mapped peer, and no web server keeps the admin interface of Caddy
# (`SRV-396`, `SRV-397`).
host-reach:
    python3 scripts/host_reach.py lint

# The dev container (`.devcontainer/README.md`): the toolchain, the relay and
# the client in one container, PostgreSQL, Redis and Garage beside it from the
# images of `docker-compose.yml`. The container runs as the user of the clone.
devcontainer := 'DEV_UID="$(id -u)" DEV_GID="$(id -g)" docker compose -f docker-compose.yml -f .devcontainer/compose.yml'

# Build the dev container and start it with its services, on the host.
devcontainer-up:
    {{devcontainer}} up -d --build dev

# A shell in the dev container, on the host.
devcontainer-shell:
    {{devcontainer}} exec dev bash

# Stop the dev container and its services, on the host.
devcontainer-down:
    {{devcontainer}} down

# The test stack a phone reaches: the certificates, the Garage init, the relay,
# then the client over HTTPS on port 8443 (`scripts/dev_stack.py`). `host` is
# the address of the host on the network of the phone, and goes into the
# certificate.

# The test stack a phone reaches, inside the dev container.
phone-stack host="":
    python3 scripts/dev_stack.py up {{ if host == "" { "" } else { "--host " + host } }}

# One request for the page and one for the relay, through HTTPS, trusting the
# authority of the stack alone, then one object put and read back through the
# links the relay presigns. It waits `wait` seconds for a first answer.

# Probe the page, the relay and the object store of the test stack over HTTPS.
phone-stack-probe wait="0":
    python3 scripts/dev_stack.py probe --wait {{wait}}

# What the CI `devcontainer` job runs, on the host: build the dev container,
# start the stack in it, and probe it from outside until the cold build of the
# client is served. The logs of the stack and of the relay print on a failure.
# `build=false` starts the image as it stands: the CI job builds it first,
# with its layer cache.

# Build the dev container, start the stack in it, and probe it from the host.
devcontainer-check build="true":
    {{devcontainer}} up -d {{ if build == "true" { "--build" } else { "" } }} dev
    mkdir -p target
    {{devcontainer}} exec -d dev bash -c 'python3 scripts/dev_stack.py up > target/dev-stack.log 2>&1'
    just phone-stack-probe 2400 || { tail -n 80 target/dev-stack.log target/dev-stack/relay.log; exit 1; }
