//! Reads the catalogue of words, `locales/fr.po`, into a Rust table that the
//! words of the interface search at compile time (`SETTINGS-074`).

#[path = "src/catalogue.rs"]
mod catalogue;

fn main() {
    println!("cargo::rerun-if-changed=locales/fr.po");
    println!("cargo::rerun-if-changed=src/catalogue.rs");
    let text = match std::fs::read_to_string("locales/fr.po") {
        Ok(text) => text,
        Err(error) => fail(&format!("locales/fr.po does not read: {error}")),
    };
    let parsed = match catalogue::parse(&text) {
        Ok(parsed) => parsed,
        Err(error) => fail(&error),
    };
    if let Err(error) = catalogue::check(&parsed) {
        fail(&error);
    }
    let Some(out_dir) = std::env::var_os("OUT_DIR") else {
        fail("Cargo sets no OUT_DIR");
    };
    let (singles, plurals) = catalogue::render(&parsed);
    for (name, rows) in [("singles.rs", singles), ("plurals.rs", plurals)] {
        let path = std::path::Path::new(&out_dir).join(name);
        if let Err(error) = std::fs::write(&path, rows) {
            fail(&format!("{} does not write: {error}", path.display()));
        }
    }
}

/// Stop the build with `why`, which Cargo prints.
fn fail(why: &str) -> ! {
    println!("cargo::error={why}");
    std::process::exit(1);
}
