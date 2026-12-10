use super::*;

/// A deep link and a climb both get the page; a built file gets itself.
#[test]
fn a_path_naming_no_file_gets_the_page() {
    let root = std::env::temp_dir().join(format!("belt-serve-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("index.html"), "<html>").unwrap();
    std::fs::write(root.join("app.wasm"), [0u8]).unwrap();
    let page = root.join("index.html");
    for uri in ["/", "/toile/0193", "/../Cargo.toml", "/missing.js"] {
        assert_eq!(resolve(&root, &uri.parse().unwrap()), page, "{uri}");
    }
    let wasm = resolve(&root, &"/app.wasm".parse().unwrap());
    assert_eq!(wasm, root.join("app.wasm"));
    assert_eq!(media_type(&wasm), "application/wasm");
    std::fs::remove_dir_all(&root).unwrap();
}

/// The headers file as the post-build hook writes it for a build served
/// at the root (`scripts/trunk_post_build.py`, `write_headers`).
const HEADERS: &str = "/*\n  Cross-Origin-Opener-Policy: same-origin\n  \
    Cross-Origin-Embedder-Policy: credentialless\n  \
    Content-Security-Policy: frame-ancestors 'none'\n\
    /ambre-sync-0123abcd_loader.js\n  Content-Security-Policy: script-src 'self' 'wasm-unsafe-eval'; frame-ancestors 'none'\n\
    /ambre-call-4567ef01_loader.js\n  Content-Security-Policy: script-src 'self' 'wasm-unsafe-eval'; frame-ancestors 'none'\n";

/// The content policies an answer of the belt's server carries for `uri`.
async fn policies(root: &Path, uri: &str) -> Vec<String> {
    let rules = Arc::new(read_rules(root));
    let resp = answer(root.to_path_buf(), rules, uri.parse().unwrap()).await;
    resp.headers()
        .get_all(header::CONTENT_SECURITY_POLICY)
        .iter()
        .map(|v| v.to_str().unwrap().to_owned())
        .collect()
}

/// `SRV-281`: the page server answers the page, a deep link and every
/// file with a policy that refuses any frame. It answers the script of
/// each worker with the worker policy the build names for it, and no
/// other file with that policy.
#[tokio::test]
async fn every_answer_refuses_a_frame_and_a_worker_script_carries_its_policy() {
    let root = std::env::temp_dir().join(format!("belt-headers-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("index.html"), "<html>").unwrap();
    std::fs::write(root.join(HEADERS_FILE), HEADERS).unwrap();
    for name in [
        "ambre-sync-0123abcd_loader.js",
        "ambre-call-4567ef01_loader.js",
        "ambre-app-0123abcd.js",
    ] {
        std::fs::write(root.join(name), "script").unwrap();
    }
    let frame = "frame-ancestors 'none'";
    let worker = "script-src 'self' 'wasm-unsafe-eval'; frame-ancestors 'none'";
    for uri in ["/", "/toile/0193", "/ambre-app-0123abcd.js", "/missing.js"] {
        assert_eq!(policies(&root, uri).await, [frame], "{uri}");
    }
    for uri in [
        "/ambre-sync-0123abcd_loader.js",
        "/ambre-call-4567ef01_loader.js",
    ] {
        assert_eq!(policies(&root, uri).await, [frame, worker], "{uri}");
    }
    std::fs::remove_dir_all(&root).unwrap();
}

/// A rule ending on `*` covers the paths under its prefix alone; any
/// other rule covers its own path alone.
#[test]
fn a_rule_covers_its_path_or_its_prefix() {
    let rules = parse_rules("/app/*\n  X-A: 1\n/app/w.js\n  X-B: 2\n");
    assert_eq!(rules.len(), 2);
    assert!(rules[0].paths.covers("/app/x/y"));
    assert!(!rules[0].paths.covers("/other"));
    assert!(rules[1].paths.covers("/app/w.js"));
    assert!(!rules[1].paths.covers("/app/w.js.br"));
}
