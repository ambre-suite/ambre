// crates/ambre-canvas/src/bin/ambre-shaders.rs
// ============================================================================
// The shader driver (`ambre-spec-budgets.md` section 5). Two modes, one per
// recipe:
//
//   * no argument: `just shaders-check` compares the committed shader IR with
//     what the WGSL shaders generate, and fails on any difference;
//   * `--write`: `just shaders-write` rewrites the committed file.
//
// A binary rather than a test, because the rewrite writes the working copy and
// a test harness must not. `required-features` keeps it out of every other
// build, the wasm one included. The generator itself is `ambre_canvas::shaders`.
// ============================================================================

use std::process::ExitCode;

use ambre_canvas::shaders;

fn main() -> ExitCode {
    let write = match std::env::args().nth(1).as_deref() {
        None => false,
        Some("--write") => true,
        Some(_) => {
            eprintln!("usage: ambre-shaders [--write]");
            return ExitCode::FAILURE;
        }
    };
    let outcome = if write {
        shaders::write()
    } else {
        shaders::check()
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("shaders: {e}");
            ExitCode::FAILURE
        }
    }
}
