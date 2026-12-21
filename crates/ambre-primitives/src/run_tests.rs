use std::path::Path;

use std::collections::BTreeSet;
use std::path::PathBuf;

use super::{
    Compile, Setup, compiles, forget_workspace_units, run_lines, target_directory, unit_stem,
};

/// A `justfile` with the two lint recipes.
fn justfile(lint: &str, wasm: &str) -> String {
    format!("lint:\n{lint}\n\nlint-wasm:\n{wasm}\n\nother:\n    cargo test\n")
}

#[test]
fn the_lint_lines_read_as_cargo_check_with_their_flags() {
    let text = justfile(
        "    cargo fmt --all --check\n    cargo clippy --workspace --all-targets --features a/b -- -D warnings",
        "    # a comment\n    RUSTFLAGS=\"-D warnings\" cargo clippy --target wasm32-unknown-unknown --lib",
    );
    let lines = compiles(&text).expect("two compile lines");
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].rustflags, None);
    assert_eq!(
        lines[0].args,
        ["--workspace", "--all-targets", "--features", "a/b"]
    );
    assert_eq!(lines[1].rustflags.as_deref(), Some("-D warnings"));
    assert_eq!(
        lines[1].args,
        ["--target", "wasm32-unknown-unknown", "--lib"]
    );
}

#[test]
fn a_line_the_gate_cannot_run_as_written_fails_closed() {
    for (line, why) in [
        (
            "    cargo clippy --config x=1",
            "changes what the gate reads",
        ),
        (
            "    cargo clippy -Zbuild-std",
            "changes what the gate reads",
        ),
        ("    cargo clippy $FLAGS", "a character the shell"),
        ("    cargo build", "no `cargo clippy` or `cargo fmt` line"),
        (
            "    RUSTFLAGS=\"$X\" cargo clippy",
            "asks the shell for an expansion",
        ),
    ] {
        let errors = compiles(&justfile(line, "    cargo clippy --lib")).expect_err(line);
        assert!(errors.iter().any(|e| e.contains(why)), "{line}: {errors:?}");
    }
}

#[test]
fn a_recipe_with_no_compile_line_or_a_parameter_fails_closed() {
    let errors = compiles(&justfile("    cargo fmt --all", "    cargo clippy --lib")).unwrap_err();
    assert!(
        errors.iter().any(|e| e.contains("holds no compile line")),
        "{errors:?}"
    );
    let errors = compiles("lint x:\n    cargo clippy\nlint-wasm:\n    cargo clippy\n").unwrap_err();
    assert!(
        errors.iter().any(|e| e.contains("takes a parameter")),
        "{errors:?}"
    );
}

// The lines of the workspace's own `justfile` parse: the gate runs them.
#[test]
fn the_lint_lines_of_the_workspace_parse() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(std::path::Path::parent)
        .map(std::path::Path::to_path_buf)
        .unwrap_or_default();
    let text = std::fs::read_to_string(root.join(super::JUSTFILE)).expect("the justfile");
    let lines = compiles(&text).expect("the lint lines parse");
    assert!(lines.len() >= 2);
}

#[test]
fn a_build_script_is_read_under_the_record_the_driver_writes_for_it() {
    assert_eq!(
        unit_stem(Path::new(
            "/t/debug/build/ambre-sync-d96ed25e6a97cc7a/build-script-build"
        ))
        .as_deref(),
        Some("build_script_build-d96ed25e6a97cc7a")
    );
    // The layout of a newer cargo: one directory per package, then the hash.
    assert_eq!(
        unit_stem(Path::new(
            "/t/debug/build/ambre-server/1f26460c104cee33/out/build_script_build"
        ))
        .as_deref(),
        Some("build_script_build-1f26460c104cee33")
    );
    assert_eq!(
        unit_stem(Path::new(
            "/t/debug/build/ambre-server/40a60acf2a2dc2d6/out/build_script_build"
        ))
        .as_deref(),
        Some("build_script_build-40a60acf2a2dc2d6")
    );
    assert_eq!(
        unit_stem(Path::new("/t/debug/deps/libambre_core-0123abcd.rlib")).as_deref(),
        Some("ambre_core-0123abcd")
    );
}

#[test]
fn the_fingerprint_of_a_workspace_unit_goes_in_both_layouts() {
    let root = std::env::temp_dir().join(format!("ambre-forget-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let old = root.join("debug/.fingerprint/ambre-core-0123");
    let old_dep = root.join("debug/.fingerprint/serde-0123");
    let new = root.join("wasm32-unknown-unknown/debug/build/ambre-core/4567/fingerprint");
    let new_out = root.join("wasm32-unknown-unknown/debug/build/ambre-core/4567/out");
    let new_dep = root.join("debug/build/serde/89ab/fingerprint");
    for dir in [&old, &old_dep, &new, &new_out, &new_dep] {
        std::fs::create_dir_all(dir).expect("a directory");
    }
    forget_workspace_units(&root);
    assert!(
        !old.exists(),
        "the old layout keeps a workspace fingerprint"
    );
    assert!(
        !new.exists(),
        "the new layout keeps a workspace fingerprint"
    );
    assert!(new_out.exists(), "the output of a workspace unit went too");
    assert!(
        old_dep.exists() && new_dep.exists(),
        "a dependency lost its fingerprint"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_driver_is_found_in_the_target_directory_cargo_names() {
    let metadata = r#"{"packages":[],"target_directory":"/shared/target","version":1}"#;
    assert_eq!(
        target_directory(metadata).as_deref(),
        Some(Path::new("/shared/target"))
    );
    for refused in [
        "",
        "not json",
        r#"{"packages":[]}"#,
        r#"{"target_directory":7}"#,
    ] {
        assert_eq!(target_directory(refused), None, "{refused}");
    }
}

/// The stand-in for the driver: it runs rustc, then writes the record the
/// driver writes, one `file` line, and logs the crate it read.
const FAKE_DRIVER: &str = r#"#!/bin/sh
rustc="$1"; shift
name=""; extra=""; src=""; prev=""
for arg in "$@"; do
  if [ "$prev" = "--crate-name" ]; then name="$arg"; fi
  case "$arg" in
    extra-filename=*) extra="${arg#extra-filename=}" ;;
    *.rs) src="$arg" ;;
  esac
  prev="$arg"
done
"$rustc" "$@" || exit $?
if [ -n "$name" ] && [ "$name" != "___" ] && [ -n "$AMBRE_GATE_OUT" ]; then
  printf 'unit\t%s\t%s\tbuild\nfile\t%s/%s\n' "$name" "$name" "$PWD" "$src" > "$AMBRE_GATE_OUT/$name$extra.tsv"
  echo "$name" >> "LOG"
fi
"#;

/// A workspace of three crates, `fixb` depending on `fixa` and `fixc` on
/// none, with the stand-in driver beside it. It sits outside the repository,
/// so no `.cargo/config.toml` of ours reaches it, and it pins our toolchain.
struct Fixture {
    root: PathBuf,
    driver: PathBuf,
    log: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Self {
        use std::os::unix::fs::PermissionsExt;
        let root =
            std::env::temp_dir().join(format!("ambre-incremental-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let write = |path: &str, text: &str| {
            let path = root.join(path);
            std::fs::create_dir_all(path.parent().expect("a parent")).expect("a directory");
            std::fs::write(path, text).expect("a file");
        };
        let toolchain = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rust-toolchain.toml"),
        )
        .expect("the toolchain file");
        write("rust-toolchain.toml", &toolchain);
        write(
            "Cargo.toml",
            "[workspace]\nmembers = [\"fixa\", \"fixb\", \"fixc\"]\nresolver = \"2\"\n",
        );
        for (name, deps) in [
            ("fixa", ""),
            ("fixb", "fixa = { path = \"../fixa\" }\n"),
            ("fixc", ""),
        ] {
            write(
                &format!("{name}/Cargo.toml"),
                &format!(
                    "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n\
                     [dependencies]\n{deps}"
                ),
            );
            write(&format!("{name}/src/lib.rs"), "pub struct Unit;\n");
        }
        let log = root.join("driver.log");
        let driver = root.join("driver.sh");
        std::fs::write(
            &driver,
            FAKE_DRIVER.replace("\"LOG\"", &format!("{:?}", log)),
        )
        .expect("the driver");
        std::fs::set_permissions(&driver, std::fs::Permissions::from_mode(0o755))
            .expect("an executable driver");
        Self { root, driver, log }
    }

    /// Runs the gate's compile over the workspace, and returns the crates the
    /// driver read.
    fn run(&self) -> BTreeSet<String> {
        let _ = std::fs::remove_file(&self.log);
        let gate = self.root.join("target/gate");
        let line = Compile {
            rustflags: None,
            args: vec!["--workspace".to_owned()],
        };
        let setup = Setup {
            root: &self.root,
            gate: &gate,
            build: &gate.join("build"),
            driver: &self.driver,
            library: None,
        };
        let compiled = run_lines(&setup, &[line]).expect("the compile");
        let records = std::fs::read_dir(&compiled.records)
            .expect("the records")
            .count();
        assert_eq!(
            records, 3,
            "the judge reads a record of each unit, a cached one too"
        );
        std::fs::read_to_string(&self.log)
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    fn edit(&self, name: &str, text: &str) {
        std::fs::write(self.root.join(name).join("src/lib.rs"), text).expect("an edit");
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn crates(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

#[test]
fn a_change_to_one_crate_reads_again_that_crate_and_its_dependents_alone() {
    let fixture = Fixture::new("change");
    assert_eq!(fixture.run(), crates(&["fixa", "fixb", "fixc"]));
    assert_eq!(
        fixture.run(),
        crates(&[]),
        "an unchanged workspace is read again"
    );
    fixture.edit("fixa", "pub struct Unit;\npub struct Other;\n");
    assert_eq!(fixture.run(), crates(&["fixa", "fixb"]));
    fixture.edit("fixc", "pub struct Edited;\n");
    assert_eq!(fixture.run(), crates(&["fixc"]));
}

#[test]
fn a_unit_cargo_calls_fresh_with_no_seal_that_holds_is_read_again() {
    let fixture = Fixture::new("fresh");
    fixture.run();
    let units = fixture.root.join("target/gate/units");
    let of = |name: &str, extension: &str| {
        std::fs::read_dir(&units)
            .expect("the cache")
            .flatten()
            .map(|entry| entry.path())
            .find(|path| {
                path.extension().is_some_and(|e| e == extension)
                    && path
                        .file_name()
                        .is_some_and(|file| file.to_string_lossy().starts_with(&format!("{name}-")))
            })
            .expect("a cached unit")
    };
    std::fs::write(of("fixc", "tsv"), "unit\tfixc\tfixc\tbuild\n").expect("a tampered record");
    assert_eq!(fixture.run(), crates(&["fixc"]), "a tampered record");
    std::fs::remove_file(of("fixc", "seal")).expect("a removed seal");
    assert_eq!(fixture.run(), crates(&["fixc"]), "a missing seal");
    std::fs::remove_file(of("fixa", "tsv")).expect("a removed record");
    assert_eq!(fixture.run(), crates(&["fixa", "fixb"]), "a missing record");

    // A cargo run by hand in the build directory of the gate compiles an edit
    // with no driver: cargo then calls the unit fresh.
    fixture.edit("fixc", "pub struct Linted;\n");
    let status = std::process::Command::new("cargo")
        .args(["check", "--quiet", "--workspace"])
        .current_dir(&fixture.root)
        .env("CARGO_TARGET_DIR", fixture.root.join("target/gate/build"))
        .env_remove("RUSTC_WORKSPACE_WRAPPER")
        .output()
        .expect("cargo");
    assert!(status.status.success());
    assert_eq!(
        fixture.run(),
        crates(&["fixc"]),
        "a unit compiled with no driver"
    );

    // An edit that keeps the time of the file escapes cargo, not the seal.
    let source = fixture.root.join("fixc/src/lib.rs");
    let time = std::fs::metadata(&source)
        .and_then(|meta| meta.modified())
        .expect("a time");
    fixture.edit("fixc", "pub struct Kept;\n");
    std::fs::File::options()
        .write(true)
        .open(&source)
        .and_then(|file| file.set_modified(time))
        .expect("the old time");
    assert_eq!(
        fixture.run(),
        crates(&["fixc"]),
        "an edit that kept the time"
    );
}

#[test]
fn the_gate_builds_in_its_own_directory_and_forgets_nothing_outside_it() {
    let fixture = Fixture::new("own");
    // A fingerprint `just lint` left in the shared target directory.
    let shared = fixture
        .root
        .join("target/debug/.fingerprint/ambre-core-0123");
    std::fs::create_dir_all(&shared).expect("a shared fingerprint");
    assert_eq!(fixture.run(), crates(&["fixa", "fixb", "fixc"]));
    assert!(
        shared.is_dir(),
        "a new driver forgot a unit of another recipe"
    );
    let built: Vec<String> = std::fs::read_dir(fixture.root.join("target/debug"))
        .expect("the shared profile")
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        built,
        [".fingerprint"],
        "the gate built into the shared directory"
    );
    assert!(fixture.root.join("target/gate/build").is_dir());
}
