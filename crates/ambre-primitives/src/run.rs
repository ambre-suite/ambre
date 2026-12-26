//! The compiles of the gate: the lint lines of the `justfile`, run through the
//! rustc driver of `driver/` (`ambre-spec-testing.md` section 2).
//!
//! The gate reads the compile lines of the `lint` and `lint-wasm` recipes. It
//! runs each one as `cargo check` with its flags and its arguments, the driver
//! standing in for rustc. So the driver compiles every unit clippy lints,
//! under the same target, `cfg` and feature set. It reads each file rustc
//! reads in the module rustc gives it (`ARCH-050`).
//!
//! The lines build into a target directory of their own, `<target>/gate/build`.
//! Clippy holds the workspace wrapper of `just lint`, so a shared directory
//! would let clippy write units the driver never read. It would also make
//! every other recipe compile the workspace again after the gate. The gate
//! still seals each record it takes (`cache.rs`). A unit whose seal no longer
//! holds loses its outputs, and cargo compiles it again through the driver,
//! then each unit that depends on it. Every other unit keeps its record
//! (`ARCH-137`, `ARCH-138`).
//!
//! A line the gate cannot run as `just` runs it fails closed. So does a failed
//! compile. So does a unit cargo builds with no record file: a cache or a
//! wrapper kept the driver out of it. So does a unit cargo still calls fresh
//! with no seal that holds once its outputs are gone.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::cache::{Cache, Digest, Opened};
use crate::scope::Scope;

/// The `justfile`, relative to the workspace root.
pub const JUSTFILE: &str = "justfile";

/// The recipes whose compile lines the gate runs.
const LINT_RECIPES: &[&str] = &["lint", "lint-wasm"];

/// The arguments that change what the gate reads, or how cargo reports it.
const BANNED_ARGS: &[&str] = &[
    "--manifest-path",
    "--target-dir",
    "--config",
    "--message-format",
    "-Z",
];

/// The characters the shell or `just` would read in a word.
const SHELL_CHARS: &[char] = &[
    '"', '\'', '`', '$', '\\', ';', '&', '|', '<', '>', '(', ')', '{', '}', '[', ']', '*', '?',
    '~', '!', '#',
];

/// The variables `cargo run` sets for the binary it runs, beside each
/// `CARGO_PKG_*` one. The gate runs the lint lines without them, as `just`
/// does.
const RUN_VARS: &[&str] = &[
    "CARGO_MANIFEST_DIR",
    "CARGO_MANIFEST_PATH",
    "CARGO_CRATE_NAME",
    "CARGO_BIN_NAME",
    "CARGO_PRIMARY_PACKAGE",
];

/// The variables that put another program between cargo and the driver. A
/// cache such as sccache would answer for the driver and write no record.
const WRAPPERS: &[&str] = &["RUSTC_WRAPPER", "CARGO_BUILD_RUSTC_WRAPPER", "RUSTC"];

/// The directory of the driver package, relative to the workspace root.
pub const DRIVER: &str = "crates/ambre-primitives/driver";

/// The variable through which the driver learns where to write its records.
const OUT: &str = "AMBRE_GATE_OUT";

/// One compile line of a lint recipe, as the `justfile` writes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Compile {
    /// The value of the `RUSTFLAGS="..."` prefix, if the line sets one.
    pub rustflags: Option<String>,
    /// The arguments of `cargo clippy` before `--`.
    pub args: Vec<String>,
}

impl Compile {
    /// The line as a message prints it.
    fn shown(&self) -> String {
        format!("cargo check {}", self.args.join(" "))
    }
}

/// The compile lines of each recipe of [`LINT_RECIPES`] in the `justfile`
/// text, in order. The parser reads a narrow grammar and fails closed on any
/// other line, since the gate must run each line as `just` runs it:
///
///   * the recipe header is the name and a colon alone, once at the start of
///     a line;
///   * a body line is indented. It is a `#` comment, a `cargo fmt` line,
///     which compiles nothing, or a compile line
///     `[RUSTFLAGS="<flags>"] cargo clippy <args> [-- <tool args>]`;
///   * a word of a compile line holds no shell character, and no argument of
///     [`BANNED_ARGS`];
///   * each recipe holds at least one compile line.
///
/// # Errors
///
/// One message per line the grammar refuses.
pub fn compiles(justfile: &str) -> Result<Vec<Compile>, Vec<String>> {
    let lines: Vec<&str> = justfile.lines().collect();
    let mut found = Vec::new();
    let mut errors = Vec::new();
    for name in LINT_RECIPES {
        let header = format!("{name}:");
        let starts: Vec<usize> = lines
            .iter()
            .enumerate()
            .filter(|(_, line)| {
                line.split_once(':')
                    .is_some_and(|(head, _)| head.split_whitespace().next() == Some(*name))
                    && !line.starts_with(char::is_whitespace)
            })
            .map(|(at, _)| at)
            .collect();
        let [start] = starts.as_slice() else {
            errors.push(format!(
                "{JUSTFILE}: the recipe `{name}` is declared {} times, where the gate reads it \
                 once, so the gate fails closed",
                starts.len()
            ));
            continue;
        };
        if lines.get(*start).map(|line| line.trim_end()) != Some(header.as_str()) {
            errors.push(format!(
                "{JUSTFILE}:{}: the recipe `{name}` takes a parameter or a dependency, which the \
                 gate does not run, so the gate fails closed: write `{header}` alone",
                start + 1
            ));
            continue;
        }
        let before = found.len();
        let body = lines
            .iter()
            .enumerate()
            .skip(start + 1)
            .take_while(|(_, line)| line.is_empty() || line.starts_with(char::is_whitespace));
        for (at, line) in body {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            match compile_line(line) {
                Ok(Some(compile)) => found.push(compile),
                Ok(None) => {}
                Err(why) => errors.push(format!(
                    "{JUSTFILE}:{}: {why}, so the gate cannot show it compiles what the lint \
                     compiles, and fails closed",
                    at + 1
                )),
            }
        }
        if found.len() == before {
            errors.push(format!(
                "{JUSTFILE}: the recipe `{name}` holds no compile line, so the gate reads nothing \
                 of it, and fails closed"
            ));
        }
    }
    if errors.is_empty() {
        Ok(found)
    } else {
        Err(errors)
    }
}

/// One body line of a lint recipe, comments set aside. `None` for a
/// `cargo fmt` line, which compiles nothing.
fn compile_line(line: &str) -> Result<Option<Compile>, String> {
    let (rustflags, rest) = match line.strip_prefix("RUSTFLAGS=\"") {
        Some(quoted) => {
            let Some((flags, rest)) = quoted.split_once('"') else {
                return Err("the RUSTFLAGS value has no closing quote".to_owned());
            };
            if flags.contains(['$', '\\', '`']) {
                return Err("the RUSTFLAGS value asks the shell for an expansion".to_owned());
            }
            if !rest.starts_with(' ') {
                return Err("the RUSTFLAGS value runs into the command".to_owned());
            }
            (Some(flags.to_owned()), rest)
        }
        None => (None, line),
    };
    let words: Vec<&str> = rest.split_whitespace().collect();
    if let Some(word) = words.iter().find(|word| word.contains(SHELL_CHARS)) {
        return Err(format!(
            "the word {word:?} holds a character the shell or just would read"
        ));
    }
    match words.as_slice() {
        ["cargo", "fmt", ..] if rustflags.is_none() => return Ok(None),
        ["cargo", "clippy", ..] => {}
        _ => return Err("the line is no `cargo clippy` or `cargo fmt` line".to_owned()),
    }
    let rest = words.get(2..).unwrap_or_default();
    let args = match rest.iter().position(|word| *word == "--") {
        Some(at) => rest.get(..at).unwrap_or_default(),
        None => rest,
    };
    if let Some(word) = args
        .iter()
        .find(|word| BANNED_ARGS.iter().any(|banned| word.starts_with(banned)))
    {
        return Err(format!(
            "the argument {word:?} changes what the gate reads, or how cargo reports it"
        ));
    }
    Ok(Some(Compile {
        rustflags,
        args: args.iter().map(|word| (*word).to_owned()).collect(),
    }))
}

/// What the compiles gave: the record files of the driver, and the features
/// cargo turned on for a shipped build of each package.
#[derive(Debug, Default)]
pub struct Compiled {
    /// The directory of the record files.
    pub records: PathBuf,
    /// The features of each package, by its canonical manifest.
    pub features: BTreeMap<PathBuf, BTreeSet<String>>,
}

/// A cargo command with no variable of `cargo run` or of a wrapper. It runs
/// at the root of the repository, where rustup picks the pinned toolchain,
/// so no command names one (`ARCH-075`).
fn cargo(root: &Path) -> Command {
    let mut command = Command::new("cargo");
    command.current_dir(root);
    for (name, _) in std::env::vars_os() {
        let drop = name.to_str().is_some_and(|name| {
            RUN_VARS.contains(&name)
                || WRAPPERS.contains(&name)
                || name.starts_with("CARGO_PKG_")
                || name == "CARGO_ENCODED_RUSTFLAGS"
                || name == "RUSTC_WORKSPACE_WRAPPER"
        });
        if drop {
            command.env_remove(name);
        }
    }
    command
}

/// Builds the driver on the pinned nightly and runs through it every lint line
/// `keep` takes. The lines build in `<target>/gate/build`, each narrowed to the
/// crates of `scope` (`narrow.rs`). The records land under `target/gate/records`.
///
/// # Errors
///
/// Each failure, in words: a driver that does not build, a line that does not
/// parse or fails, a unit the driver did not read.
pub fn compile(
    root: &Path,
    scope: &Scope,
    keep: fn(&Compile) -> bool,
) -> Result<Compiled, Vec<String>> {
    let justfile = std::fs::read_to_string(root.join(JUSTFILE))
        .map_err(|e| vec![format!("{JUSTFILE}: {e}")])?;
    let mut lines = compiles(&justfile)?;
    lines.retain(keep);
    let lines = match scope {
        Scope::Workspace => lines,
        Scope::Crates { read, members } => {
            let names = members.keys().cloned().collect();
            crate::narrow::lines(root, &lines, &names, read, &|| cargo(root))?
        }
    };
    // Cargo reads its configuration from the root of the disk (`-C /`). The
    // `build-std` key of the repository's config would link a second `std`
    // beside rustc's own. Rustup picks the toolchain where the command starts,
    // the root of the repository.
    let manifest = root.join(DRIVER).join("Cargo.toml");
    let built = cargo(root)
        .args(["-Z", "unstable-options", "-C", "/"])
        .args(["build", "--quiet", "--release", "--manifest-path"])
        .arg(&manifest)
        .status();
    if !built.is_ok_and(|status| status.success()) {
        return Err(vec![format!(
            "the driver {DRIVER} does not build on the pinned toolchain. It needs the \
             rustc-dev component: rustup component add rustc-dev, run from the root of \
             the repository"
        )]);
    }
    let driver = driver_target(root, &manifest)?.join("release/ambre-primitives-driver");
    let sysroot = cargo_sysroot(root)?;
    let target =
        std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from);
    let target = if target.is_absolute() {
        target
    } else {
        root.join(target)
    };
    let library = std::env::var_os("LD_LIBRARY_PATH").map_or_else(
        || sysroot.join("lib").into_os_string(),
        |old| {
            let mut path = sysroot.join("lib").into_os_string();
            path.push(":");
            path.push(old);
            path
        },
    );
    let gate = target.join("gate");
    run_lines(
        &Setup {
            root,
            gate: &gate,
            build: &gate.join("build"),
            driver: &driver,
            library: Some(library),
        },
        &lines,
    )
}

/// Where the compile lines run, and through which driver.
pub struct Setup<'a> {
    /// The root of the workspace, where each line runs.
    pub root: &'a Path,
    /// The directory of the gate, `<target>/gate`: its cache and the records
    /// the judge reads.
    pub gate: &'a Path,
    /// The target directory the lines build into, `<target>/gate/build`. No
    /// other recipe builds there, so the gate never makes another recipe
    /// compile the workspace again.
    pub build: &'a Path,
    /// The driver cargo runs in place of rustc for each workspace unit.
    pub driver: &'a Path,
    /// The library path the driver needs to load `rustc_driver`, if any.
    pub library: Option<std::ffi::OsString>,
}

/// Which run of one compile line this is. A line runs again once, after the
/// gate deleted the outputs of each unit cargo called fresh with no seal
/// that holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Attempt {
    First,
    Again,
}

/// Runs every compile line through the driver, and reads again only the
/// units whose record no longer holds (`ARCH-137`, `ARCH-138`). The records
/// of every unit the lines name land in `<target>/gate/records`, and no other
/// record (`ARCH-139`).
///
/// # Errors
///
/// Each failure, in words: a line that fails, a unit the driver did not read.
pub fn run_lines(setup: &Setup<'_>, lines: &[Compile]) -> Result<Compiled, Vec<String>> {
    let Some(digest) = Digest::of_file(setup.driver) else {
        return Err(vec![format!(
            "the driver {} cannot be read, so the gate cannot seal what it reads, and fails \
             closed",
            setup.driver.display()
        )]);
    };
    let (mut cache, opened) = Cache::open(setup.gate, digest);
    if opened == Opened::Reset {
        // No record of the cache answers for this driver, so every unit a
        // lint line names must compile again through it.
        forget_workspace_units(setup.build);
        println!("primitives: a new driver, so every workspace unit is read again");
    }
    let dropped = cache.drop_stale();
    if dropped > 0 {
        println!("primitives: {dropped} sealed units changed since the driver read them");
    }
    let mut compiled = Compiled::default();
    let mut named = BTreeSet::new();
    let mut errors = Vec::new();
    for line in lines {
        let mut attempt = Attempt::First;
        loop {
            let stale = run_line(
                setup,
                line,
                &mut cache,
                &mut compiled,
                &mut named,
                &mut errors,
            );
            if stale.is_empty() {
                break;
            }
            if attempt == Attempt::Again {
                errors.extend(stale.iter().map(|name| {
                    format!(
                        "{}: cargo calls {name} fresh and holds no record the gate sealed, \
                         even after its outputs went, so the gate cannot read it, and fails \
                         closed",
                        line.shown()
                    )
                }));
                break;
            }
            println!(
                "primitives: {} units fresh to cargo with no seal that holds, read again",
                stale.len()
            );
            attempt = Attempt::Again;
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    compiled.records = cache.publish(&named).map_err(|e| vec![e])?;
    Ok(compiled)
}

/// Runs one compile line through the driver. Takes and seals the record of
/// each unit cargo compiled, and checks the seal of each unit it calls
/// fresh. Returns the name of each fresh unit whose seal does not hold,
/// whose outputs it deleted, so the line must run again.
fn run_line(
    setup: &Setup<'_>,
    line: &Compile,
    cache: &mut Cache,
    compiled: &mut Compiled,
    named: &mut BTreeSet<String>,
    errors: &mut Vec<String>,
) -> Vec<String> {
    let root = setup.root;
    let out = cache.line();
    let mut command = cargo(root);
    command
        .arg("check")
        .args(&line.args)
        .arg("--message-format=json")
        .arg("--quiet")
        .env("CARGO_TARGET_DIR", setup.build)
        .env("RUSTC_WORKSPACE_WRAPPER", setup.driver)
        .env(OUT, &out)
        // The incremental cache keys the lint set: a driver rebuilt with
        // another set fails on it with an internal compiler error.
        .env("CARGO_INCREMENTAL", "0");
    if let Some(library) = &setup.library {
        command.env("LD_LIBRARY_PATH", library);
    }
    if let Some(flags) = &line.rustflags {
        command.env("RUSTFLAGS", flags);
    }
    let started = std::time::Instant::now();
    let output = match command.output() {
        Ok(output) => output,
        Err(e) => {
            errors.push(format!("{}: cannot run cargo: {e}", line.shown()));
            return Vec::new();
        }
    };
    // The time of each line, which the budget row of the gate reads
    // (`ambre-spec-budgets.md`).
    println!(
        "primitives: {} in {:.1} s",
        line.shown(),
        started.elapsed().as_secs_f64()
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let diagnostics: Vec<String> = stdout.lines().filter_map(error_text).collect();
        let tail: Vec<&str> = stderr.lines().rev().take(20).collect();
        let tail: Vec<&str> = tail.into_iter().rev().collect();
        errors.push(format!(
            "{} fails, so the gate cannot read what rustc compiles:\n{}{}",
            line.shown(),
            diagnostics.join(""),
            tail.join("\n")
        ));
        return Vec::new();
    }
    let mut count = 0_usize;
    let mut stale = Vec::new();
    for message in stdout.lines() {
        let found = match artifact(root, message) {
            Ok(Some(found)) => found,
            Ok(None) => continue,
            Err(error) => {
                errors.push(format!("{}: {error}", line.shown()));
                continue;
            }
        };
        count += 1;
        if !found.test {
            compiled
                .features
                .entry(found.manifest)
                .or_default()
                .extend(found.features);
        }
        match found.freshness {
            Freshness::Compiled => match cache.take(&out, &found.stems, &found.outputs) {
                Some(stem) => {
                    named.insert(stem);
                }
                None => errors.push(format!(
                    "{}: cargo built {} and the driver wrote no record of it, so the gate \
                     cannot read it, and fails closed",
                    line.shown(),
                    found.name
                )),
            },
            Freshness::Fresh => match cache.holds(&found.stems, &found.outputs) {
                Some(stem) => {
                    named.insert(stem);
                }
                None => {
                    // Cargo compiles a unit again once one of its outputs is
                    // gone, and each unit that depends on it after it.
                    for output in &found.outputs {
                        let _ = std::fs::remove_file(output);
                    }
                    stale.push(found.name);
                }
            },
        }
    }
    if count == 0 {
        errors.push(format!(
            "{} names no unit of the workspace, so the gate reads nothing and fails closed",
            line.shown()
        ));
    }
    stale
}

/// The target directory cargo built the driver into. Cargo is asked the way
/// the build asks it. The answer then holds `CARGO_TARGET_DIR`, a relative
/// value of it and a `build.target-dir` key as the build read them.
fn driver_target(root: &Path, manifest: &Path) -> Result<PathBuf, Vec<String>> {
    let output = cargo(root)
        .args(["-Z", "unstable-options", "-C", "/"])
        .args([
            "metadata",
            "--format-version",
            "1",
            "--no-deps",
            "--manifest-path",
        ])
        .arg(manifest)
        .output()
        .map_err(|e| vec![format!("cannot run cargo metadata on {DRIVER}: {e}")])?;
    let target = output
        .status
        .success()
        .then(|| target_directory(&String::from_utf8_lossy(&output.stdout)))
        .flatten();
    target.ok_or_else(|| {
        vec![format!(
            "cargo metadata names no target directory for {DRIVER}, so the gate cannot find \
             the driver it built, and fails closed"
        )]
    })
}

/// The `target_directory` of the JSON `cargo metadata` prints.
fn target_directory(metadata: &str) -> Option<PathBuf> {
    serde_json::from_str::<serde_json::Value>(metadata)
        .ok()?
        .get("target_directory")?
        .as_str()
        .map(PathBuf::from)
}

/// The sysroot of the pinned toolchain, whose `lib` holds the `rustc_driver`
/// the driver links.
fn cargo_sysroot(root: &Path) -> Result<PathBuf, Vec<String>> {
    let output = Command::new("rustc")
        .args(["--print", "sysroot"])
        .current_dir(root)
        .output()
        .map_err(|e| vec![format!("cannot run rustc: {e}")])?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if !output.status.success() || text.is_empty() {
        return Err(vec!["rustc prints no sysroot".to_owned()]);
    }
    Ok(PathBuf::from(text))
}

/// Drops the fingerprint of every unit of a workspace package, so cargo
/// compiles each one again through the driver. A dependency stays fresh.
///
/// Cargo keeps a fingerprint in one of two layouts of the build directory:
/// `<profile>/.fingerprint/<package>-<hash>` before 1.101, and
/// `<profile>/build/<package>/<hash>/fingerprint` since. The gate drops both,
/// so it holds on either cargo.
fn forget_workspace_units(target: &Path) {
    let Ok(profiles) = std::fs::read_dir(target) else {
        return;
    };
    let mut profile_dirs: Vec<PathBuf> = vec![target.join("debug")];
    for entry in profiles.flatten() {
        profile_dirs.push(entry.path().join("debug"));
    }
    for profile in profile_dirs {
        for unit in workspace_entries(&profile.join(".fingerprint")) {
            let _ = std::fs::remove_dir_all(unit);
        }
        for package in workspace_entries(&profile.join("build")) {
            let Ok(hashes) = std::fs::read_dir(&package) else {
                continue;
            };
            for hash in hashes.flatten() {
                let _ = std::fs::remove_dir_all(hash.path().join("fingerprint"));
            }
        }
    }
}

/// Each entry of one directory named after a workspace package.
fn workspace_entries(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("ambre-"))
        .map(|entry| entry.path())
        .collect()
}

/// Whether cargo compiled a unit in a line, or called it fresh.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Freshness {
    Compiled,
    Fresh,
}

/// One unit of the workspace that a message of cargo names.
struct Artifact {
    name: String,
    manifest: PathBuf,
    features: BTreeSet<String>,
    test: bool,
    /// Whether cargo compiled the unit in this line, or called it fresh.
    freshness: Freshness,
    /// Each file the unit wrote, as cargo names it.
    outputs: Vec<PathBuf>,
    /// The stem of each file the unit wrote, `lib` set apart: the driver names
    /// its record file after it.
    stems: Vec<String>,
}

/// The unit one message of cargo describes. `None` for another message, and
/// for a unit of a package outside the workspace or vendored into it.
fn artifact(root: &Path, message: &str) -> Result<Option<Artifact>, String> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(message) else {
        return Ok(None);
    };
    if value.get("reason").and_then(serde_json::Value::as_str) != Some("compiler-artifact") {
        return Ok(None);
    }
    let Some(manifest) = value
        .get("manifest_path")
        .and_then(serde_json::Value::as_str)
    else {
        return Err("an artifact message names no manifest".to_owned());
    };
    let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let manifest = std::fs::canonicalize(manifest).unwrap_or_else(|_| PathBuf::from(manifest));
    if !manifest.starts_with(&root) || manifest.starts_with(root.join("vendor")) {
        return Ok(None);
    }
    let name = value
        .pointer("/target/name")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let kinds: Vec<&str> = value
        .pointer("/target/kind")
        .and_then(serde_json::Value::as_array)
        .map(|kinds| kinds.iter().filter_map(serde_json::Value::as_str).collect())
        .unwrap_or_default();
    let Some(test) = value
        .pointer("/profile/test")
        .and_then(serde_json::Value::as_bool)
    else {
        return Err(format!(
            "{name}: an artifact names no test flag in its profile, so the gate cannot tell a \
             test build from a shipped one, and fails closed"
        ));
    };
    let test = test
        || kinds
            .iter()
            .any(|kind| matches!(*kind, "test" | "bench" | "example"));
    let Some(features) = value
        .get("features")
        .and_then(serde_json::Value::as_array)
        .map(|names| {
            names
                .iter()
                .filter_map(serde_json::Value::as_str)
                .map(str::to_owned)
                .collect()
        })
    else {
        return Err(format!(
            "{name}: an artifact names no feature list, so the gate cannot show which features \
             cargo turned on, and fails closed"
        ));
    };
    let stems = value
        .get("filenames")
        .and_then(serde_json::Value::as_array)
        .map(|names| {
            names
                .iter()
                .filter_map(serde_json::Value::as_str)
                .filter_map(|file| unit_stem(Path::new(file)))
                .collect()
        })
        .unwrap_or_default();
    // A message with no `fresh` flag reads as a compile, which must leave a
    // record: the gate fails closed on it.
    let freshness = if value.get("fresh").and_then(serde_json::Value::as_bool) == Some(true) {
        Freshness::Fresh
    } else {
        Freshness::Compiled
    };
    let outputs = value
        .get("filenames")
        .and_then(serde_json::Value::as_array)
        .map(|names| {
            names
                .iter()
                .filter_map(serde_json::Value::as_str)
                .map(PathBuf::from)
                .collect()
        })
        .unwrap_or_default();
    Ok(Some(Artifact {
        name,
        manifest,
        features,
        test,
        freshness,
        outputs,
        stems,
    }))
}

/// The stem of the record the driver writes for the unit cargo built as
/// `file`.
///
/// A library or a binary is named by its crate and its hash, the record's own
/// stem, with a `lib` prefix dropped. A build script is the exception: cargo
/// names its file with no hash. The driver compiled it as the crate
/// `build_script_build` with that hash, so the record takes that name.
///
/// Cargo puts the file in one of two layouts. Before 1.101 it is
/// `build/<package>-<hash>/build-script-build`. Since then it is
/// `build/<package>/<hash>/out/build_script_build`. Every build script of the
/// workspace bears one name. A stem without the hash makes two of them share
/// one record, and the gate then reads only the last one.
fn unit_stem(file: &Path) -> Option<String> {
    let stem = file.file_stem()?.to_string_lossy();
    if stem == "build-script-build" {
        let dir = file.parent()?.file_name()?.to_string_lossy();
        let (_, hash) = dir.rsplit_once('-')?;
        return Some(format!("build_script_build-{hash}"));
    }
    if stem == "build_script_build" {
        let hash = file.parent()?.parent()?.file_name()?.to_string_lossy();
        return Some(format!("build_script_build-{hash}"));
    }
    Some(stem.strip_prefix("lib").unwrap_or(&stem).to_owned())
}

/// The rendered text of one compiler error that a message of cargo carries.
fn error_text(message: &str) -> Option<String> {
    let value = serde_json::from_str::<serde_json::Value>(message).ok()?;
    if value.get("reason").and_then(serde_json::Value::as_str) != Some("compiler-message") {
        return None;
    }
    let inner = value.get("message")?;
    if inner.get("level").and_then(serde_json::Value::as_str) != Some("error") {
        return None;
    }
    inner
        .get("rendered")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
}

#[cfg(test)]
#[path = "run_tests.rs"]
mod tests;
